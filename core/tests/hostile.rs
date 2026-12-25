mod common;
use common::*;
use pcb_core::camera::Camera;
use pcb_core::{load_bytes, raster, recognize, Error, Format, LoadOptions, Model};
use std::time::{Duration, Instant};

const FULL: &str = "%FSLAX36Y36*%%MOMM*%G04 #@! TF.FileFunction,Copper,L1,Top*%AMT*$3=$1x2+(1-$2)/3*4,1,3,0,0,2,0,0,1,0,0,$3*\
    1,0,0.3,0.4,0.4*7,0,0,4,2,0.5,45*6,0,0,10,1,1,2,0.2,12,0*%%ADD10C,1X0.2*%%ADD11O,2X1X0.3*%%ADD12T,1X2*%%ADD13P,1X5X3*%\
    D10*G75*X0Y0D02*G03*X5000000Y5000000I2500000J2500000D01*G74*G02*X0Y0I2500000J2500000D01*G36*X0Y0D02*G01*X9000000D01*Y9000000D01*X0Y0D01*G37*\
    %LPC*%%LMX*%%LR33*%%LS0.7*%D11*X1000000Y1000000D03*%ABD20*%D12*X0Y0D03*X2000000D02*X3000000D01*%AB*%%SRX3Y2I10J10*%D20*X0Y0D03*%SR*%%LPD*%D13*X5000000D03*M02*";
const DRILL: &str = "M48\n;FILE_FORMAT=3:3\nMETRIC,TZ\nT1C1.0\nT02F1S2C0.8\n%\nG05\nT1\nX1000Y1000\nR3X1000\nX0Y0G85X5Y5\nM25\nX1Y1\nM01\nM02X1Y1\nM08\n\
    T2\nG00X0Y0\nM15\nG02X10Y10A5\nG03X1Y1I3J3\nM16\nG93X0Y0\nG91\nX5\nM30\n";

/// Whatever comes out must be safe to draw.
fn check(data: &[u8]) {
    let options = LoadOptions { max_pieces: 100_000, max_time: Duration::from_secs(5), ..LoadOptions::default() };
    let Ok(m) = load_bytes(data, "x.gbr", &options) else { return };
    valid(&m);
    assert_eq!(raster::render(&m, 24, 24, false).len(), 24 * 24 * 4);
}
fn valid(m: &Model) {
    assert!(m.indices.len().is_multiple_of(3) && m.indices.iter().all(|&i| (i as usize) < m.vertices.len()));
    assert!(m.center.iter().chain(&m.size).all(|c| c.is_finite()) && m.size.iter().all(|s| *s >= 0.0));
    for c in &m.capsules {
        assert!([c.a, c.b, [c.radius, c.inner]].iter().flatten().all(|v| v.is_finite()) && c.radius >= 0.0);
        assert!(((c.tag >> 8) as usize) < m.order_count);
    }
    assert!(m.vertices.iter().all(|v| v.position.iter().all(|c| c.is_finite()) && ((v.tag >> 8) as usize) < m.order_count));
    assert!(m.capsules.windows(2).all(|w| w[0].tag >> 8 <= w[1].tag >> 8));
}

struct Random(u64);
impl Random {
    fn next(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % below.max(1)
    }
}

#[test]
fn cut_off_at_every_place() {
    for text in [FULL, DRILL] {
        check(text.as_bytes());
        for n in 0..text.len() {
            check(&text.as_bytes()[..n]);
        }
    }
}

#[test]
fn changed_at_random() {
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let rounds = std::env::var("ROUNDS").ok().and_then(|r| r.parse().ok()).unwrap_or(4000);
    let pieces: [&[u8]; 16] =
        [b"9999999999", b"-", b".", b"%", b"*", b"D01*", b"D03*", b"G36*", b"G37*", b"%LPC*%", b"%SR*%", b"%AB*%", b"X", b"0", b"$1", b"\xff\x00"];
    for round in 0..rounds {
        let mut data = if round % 3 == 0 { DRILL } else { FULL }.as_bytes().to_vec();
        for _ in 0..=random.next(6) {
            let at = random.next(data.len());
            match random.next(4) {
                0 => data[at] = random.next(256) as u8,
                1 => drop(data.splice(at..at, pieces[random.next(pieces.len())].iter().copied())),
                2 => {
                    let end = (at + random.next(30)).min(data.len());
                    data.drain(at..end);
                }
                _ => data[at] = b"0123456789XYIJDGM*%"[random.next(19)],
            }
        }
        check(&data);
    }
}

#[test]
fn random_bytes() {
    let mut random = Random(77);
    for _ in 0..500 {
        let data: Vec<u8> = (0..random.next(2000)).map(|_| random.next(256) as u8).collect();
        check(&data);
        let mut text = b"%FSLAX24Y24*%".to_vec();
        text.extend((0..random.next(3000)).map(|_| b"0123456789XYIJDGMLPSRAB*%.,+-\n"[random.next(30)]));
        check(&text);
    }
}

#[test]
fn bombs() {
    let start = Instant::now();
    let limited = |text: &str| {
        let m = load(text);
        assert!(m.note.contains("very detailed"), "{}", m.note);
        assert!(m.capsules.len() + m.vertices.len() + m.indices.len() / 3 <= 4_000_000);
        valid(&m);
    };
    limited(&gerber("%SRX999999Y999999I1J1*%D10*X0Y0D03*%SR*%"));
    // Each block has ten times the block before.
    let mut text = String::from("%ABD100*%D10*X0Y0D03*%AB*%");
    for i in 101..115 {
        text += &format!("%ABD{i}*%D{}*{}%AB*%", i - 1, "X0Y0D03*".repeat(10));
    }
    assert!(error(gerber(&format!("{text}D10*X0Y0D03*D114*X0Y0D03*")).as_bytes()).contains("very detailed"));
    limited("M48\nMETRIC,TZ,000.000\nT1C1\n%\nT1\nX0Y0\nM25\nR99999X1\nM01\nM02X1Y1\nM02X1Y1\nM02X1Y1\nM02X1Y1\nR99999X1\nR99999X1\nR99999X1\nR99999X1\n\
        M25\nR99999X1\nR99999X1\nR99999X1\nR99999X1\nR99999X1\nR99999X1\nR99999X1\nR99999X1\nR99999X1\nR99999X1\nM01\nM02X1Y1\nM02X1Y1\nM02X1Y1\nM02X1Y1\n");
    // Nested without an end, and brackets without an end
    check(gerber(&"%ABD20*%%SRX2Y2I1J1*%D10*X0Y0D03*".repeat(5000)).as_bytes());
    check(gerber(&format!("%AMQ*1,1,{}1,0,0*%%ADD20Q*%D20*X0Y0D03*", "(".repeat(100_000))).as_bytes());
    check(gerber("%AMQ*6,0,0,1e9,1e-9,0,1e9,1,1,0*5,1,1e9,0,0,1,0*%%ADD20Q*%D20*X0Y0D03*").as_bytes());
    println!("{:?}", start.elapsed());
    assert!(start.elapsed() < Duration::from_secs(60));
}

/// Small files that kept version 1.0.0 busy for minutes, or that took gigabytes.
#[test]
fn small_files_with_much_work() {
    let quick = |name: &str, data: &[u8], note: &str| {
        let start = Instant::now();
        let options = LoadOptions { max_time: Duration::from_secs(4), ..LoadOptions::default() };
        let loaded = load_bytes(data, "x", &options);
        if let Ok(m) = &loaded {
            valid(m);
            raster::render(m, 512, 512, false);
        }
        let said = loaded.map_or_else(|e| e.to_string(), |m| m.note);
        assert!(said.contains(note), "{name}: {said}");
        assert!(start.elapsed() < Duration::from_secs(15), "{name}: {:?}", start.elapsed());
    };
    let mut random = Random(5);
    let mut points = |n: usize| (0..n).map(|_| format!("X{}Y{}D01*", random.next(100_000_000), random.next(100_000_000))).collect::<String>();
    // One large area, a million times
    let area = "G36*X0Y0D02*X100000000D01*Y100000000D01*X0Y0D01*G37*";
    quick("areas", gerber(&format!("%SRX1000Y1000I0J0*%{area}%SR*%")).as_bytes(), "very detailed");
    quick("discs", gerber(&format!("%ADD12C,200*%D12*{}", "X0Y0D03*%LPC*%X1Y0D03*%LPD*%".repeat(100_000))).as_bytes(), "very detailed");
    quick("tangle", gerber(&format!("G36*X0Y0D02*{}G37*", points(20_000))).as_bytes(), "only their edge");
    // Much work for apertures that paint nothing, in one block of commands
    let lines = "1,0,0.5,3,0,0*".repeat(3000);
    let empty = "ADD20Q*".repeat(20_000);
    quick("macros", gerber(&format!("%AMQ*{lines}%%{empty}%D10*X0Y0D03*")).as_bytes(), "");
    let turns = "1,1,1,3,0,0*1,0,0.5,3,0,0*".repeat(9_000);
    quick("holes", gerber(&format!("%AMQ*{turns}%%ADD20Q*%D20*X0Y0D03*D10*X0Y0D03*")).as_bytes(), "");
    quick("stars", format!("%FSLAX36Y36*%%{}", "*".repeat(20_000_000)).as_bytes(), "empty");
    quick("one line", format!("M48\nMETRIC\nT1C1\n%\nT1\n{}\nM30\n", "X1Y1".repeat(5_000_000)).as_bytes(), "");
}

#[test]
fn stops_in_time() {
    let text = gerber(&format!("D10*{}", "X0Y0D02*X1000Y1000D01*".repeat(200_000)));
    let cancel = LoadOptions { cancelled: &|| true, ..LoadOptions::default() };
    assert_eq!(load_bytes(text.as_bytes(), "", &cancel).err(), Some(Error::Cancelled));
    let short = LoadOptions { max_time: Duration::from_millis(1), ..LoadOptions::default() };
    let m = load_bytes(text.as_bytes(), "", &short);
    assert!(m.is_ok_and(|m| m.note.contains("too long")));
}

#[test]
fn other_files_get_a_clear_message() {
    assert!(error(b"").contains("empty") && error(b" \r\n").contains("empty"));
    for other in [
        &b"PK\x03\x04\x00\x00\x00"[..],
        b"<gml:FeatureCollection xmlns:gml=\"http://www.opengis.net/gml\"><gml:pos>X1Y2</gml:pos></gml:FeatureCollection>",
        b"Dear reader,\nthis is a letter. * It has stars *.\n",
        b"T1 M6\nG0 X0 Y0 Z5\nG1 Z-1 F100\nX10Y10\nM30\n",
        b"G28\nG1 X10 Y10 E1\nX5Y5\nT0\n",
        b"\x89PNG\r\n\x1a\n\0\0",
    ] {
        assert!(error(other).contains("not a Gerber or Excellon file"), "{}", String::from_utf8_lossy(other));
    }
    assert!(error(gerber("").as_bytes()).contains("empty"));
    assert_eq!(recognize(DRILL.as_bytes()), Some(Format::Excellon));
    assert_eq!(recognize(FULL.as_bytes()), Some(Format::Gerber));
}

#[test]
fn camera() {
    let mut c = Camera::default();
    c.set_size([100.0, 50.0]);
    c.set_viewport(800.0, 600.0, [0.0; 3]);
    near(c.points_per_mm(), 800.0 / 100.0 / 1.12, 1e-9);
    // The point under the pointer stays there.
    let before = c.under(120.0, -80.0);
    c.zoom(3.0, 120.0, -80.0);
    let after = c.under(120.0, -80.0);
    near(before[0], after[0], 1e-9);
    near(before[1], after[1], 1e-9);
    near(c.magnification(), 3.0, 1e-9);
    c.pan(40.0, 0.0);
    near(c.under(160.0, -80.0)[0], before[0], 1e-9);
    // A window of another size keeps the scale, unless everything is shown.
    let scale = c.points_per_mm();
    c.set_viewport(400.0, 300.0, [0.0; 3]);
    near(c.points_per_mm(), scale, 1e-9);
    c.fit();
    c.set_viewport(800.0, 600.0, [0.0; 3]);
    near(c.magnification(), 1.0, 1e-9);
    // What is covered at the edges stays free.
    c.set_viewport(800.0, 600.0, [100.0, 40.0, 60.0]);
    near(c.points_per_mm(), 700.0 / 100.0 / 1.12, 1e-9);
    near(c.under(50.0, 10.0)[0], 0.0, 1e-9);
    near(c.under(50.0, 10.0)[1], 0.0, 1e-9);
    // No way to get lost
    for _ in 0..100 {
        c.zoom(10.0, 0.0, 0.0);
        c.pan(1e9, -1e9);
        c.zoom(f64::NAN, 0.0, 0.0);
        c.pan(f64::INFINITY, 0.0);
    }
    assert!(c.points_per_mm() <= 4000.0 && c.target()[0].abs() < 60.0);
    for _ in 0..100 {
        c.zoom(0.1, 5.0, 5.0);
    }
    assert!(c.magnification() > 0.09);
    c.set_size([0.0, 0.0]);
    assert!(c.points_per_mm().is_finite());
}
