mod common;
use common::*;
use pcb_core::layer::Kind;
use std::f64::consts::PI;

#[test]
fn header_formats() {
    // The same two holes, 20 mm or 1 inch apart
    for (text, x) in [
        ("M48\nMETRIC,TZ,000.000\nT1C1.0\n%\nT1\nX1000Y2000\nX21000Y2000\nM30\n", 20.0),
        ("M48\nMETRIC,LZ,000.000\nT1C1.0\n%\nT1\nX001Y002\nX021Y002\nM30\n", 20.0),
        ("M48\n;FILE_FORMAT=4:4\nMETRIC,LZ\nT1C1.0\n%\nT1\nX0001Y0002\nX0021Y0002\nM30\n", 20.0),
        ("M48\n; FORMAT={3:3/ absolute / metric / suppress leading zeros}\nFMAT,2\nMETRIC,TZ\nT1C1.0\n%\nG90\nG05\nT1\nX1000Y2000\nX21000Y2000\nT0\nM30\n", 20.0),
        ("M48\n; FORMAT={-:-/ absolute / metric / decimal}\nMETRIC\nT1C1.0\n%\nT1\nX1.0Y2.0\nX21.0Y2.0\nM30\n", 20.0),
        // Whole numbers between others with a decimal point
        ("M48\nMETRIC\nT1C1.0\n%\nT1\nX1Y2.5\nX21Y2.5\nM30\n", 20.0),
        ("M48\nM71\nT1C1.0\n%\nT1\nX1.0Y2.0\nX21.0\nM30\n", 20.0),
        ("M48\nINCH,LZ\nT1C0.0394\n%\nT1\nX01Y01\nX02Y01\nM30\n", 25.4),
        ("M48\nINCH,TZ\nT1C0.0394\n%\nT1\nX10000Y10000\nX20000Y10000\nM30\n", 25.4),
        ("M48\nINCH\nT1F200S65C.0394\nM95\nT01\nX1.Y1.\nX2.Y1.\nM30\n", 25.4),
        ("M48\nMETRIC,TZ,000.000\nICI,ON\nT1C1.0\n%\nT1\nX1000Y2000\nX20000\nM30\n", 20.0),
    ] {
        let m = load(text);
        near(m.size[0], x + 1.0, 0.01);
        near(m.size[1], 1.0, 0.01);
        assert_eq!(m.note, "", "{text}");
        assert_eq!((m.tools.len(), m.tools[0].holes, m.tools[0].slots), (1, 2, 0));
        near(m.tools[0].diameter, 1.0, 0.001);
        assert_eq!(m.metric, x == 20.0);
    }
}

#[test]
fn guessed_formats_are_named() {
    let m = load("M48\nMETRIC,TZ\nT1C1.0\n%\nT1\nX1000Y2000\nX21000Y2000\nM30\n");
    near(m.size[0], 21.0, 0.01);
    assert!(m.note.contains("guessed") && m.note.contains("3.3"), "{}", m.note);
    // With three decimals, this board would be 2 meters wide.
    let m = load("M48\nMETRIC,TZ\nT1C1.0\n%\nT1\nX10000Y20000\nX2010000Y20000\nM30\n");
    near(m.size[0], 201.0, 0.01);
    // Only the end of the numbers is missing.
    let m = load("M48\nMETRIC\nT1C1.0\n%\nT1\nX001Y002\nX021Y002\nM30\n");
    near(m.size[0], 21.0, 0.01);
    let m = load("%\nT1C0.8\nX1.0Y2.0\nX5.0Y2.0\nM30\n");
    assert!(m.note.contains("millimeters"), "{}", m.note);
    let m = load("%\nT1C0.02\nT1\nX1.0Y2.0\nX5.0Y2.0\nM30\n");
    assert!(m.note.contains("inches"), "{}", m.note);
    assert!(load("M48\nMETRIC\nT1\n%\nT1\nX1.0Y1.0\nM30\n").note.contains("tool size"));
    assert!(load("M48\nMETRIC\nT1C1\n%\nT1\nX1.0Y1.0\n").note.contains("no end mark"));
}

fn metric(body: &str) -> pcb_core::Model {
    load(&format!("M48\nMETRIC,TZ,000.000\nT1C1.0\nT2C2.0\nT3C3.0\n%\n{body}\nM30\n"))
}

#[test]
fn tools_and_slots() {
    let m = metric("T1\nX0Y0\nX5000Y0\nT2\nX0Y10000G85X10000Y10000\nX0Y20000");
    assert_eq!(m.tools.iter().map(|t| (t.number, t.holes, t.slots)).collect::<Vec<_>>(), [(1, 2, 0), (2, 1, 1)]);
    near(area(&m), 2.0 * PI / 4.0 + 20.0 + PI + PI, 0.1);
    // Each tool has its own color.
    assert_eq!((at(&m, 5.0, 0.0), at(&m, 5.0, 10.0), at(&m, 5.0, 5.0)), (Some(1), Some(2), None));
    // Routing, with arcs
    let m = metric("T1\nG00X0Y0\nM15\nG01X10000Y0\nX10000Y10000\nM16\nG00X20000Y0\nM15\nG03X20000Y10000A5000\nM16\nG05\nX0Y20000");
    assert_eq!((m.tools[0].holes, m.tools[0].slots), (1, 2));
    assert!(dark(&m, 10.0, 5.0) && dark(&m, 25.0, 5.0) && !dark(&m, 15.0, 5.0) && !dark(&m, 15.0, 0.0));
    let m = metric("T1\nG00X5000Y0\nM15\nG02X5000Y0I-5000J0\nM16");
    size(&m, 11.0, 11.0);
    // Without M15
    let m = metric("T1\nG00X0Y0\nG01X10000Y0\nG00X0Y5000\nG01X10000Y5000");
    assert_eq!(m.tools[0].slots, 2);
}

#[test]
fn repeats() {
    let m = metric("T1\nX0Y0\nR4X3000Y0\nX0Y10000");
    assert_eq!(m.tools[0].holes, 6);
    assert!(dark(&m, 12.0, 0.0) && dark(&m, 0.0, 10.0));
    let m = metric("T1\nM25\nX0Y0\nX2000Y0\nM01\nM02X10000Y0\nM02X10000Y0\nM08\nT2\nX0Y10000");
    assert_eq!((m.tools[0].holes, m.tools[1].holes), (6, 1));
    assert!(dark(&m, 22.0, 0.0) && dark(&m, 10.0, 0.0));
    let m = metric("T1\nG93X5000Y0\nX0Y0\nX1000Y0");
    assert!(dark(&m, 6.0, 0.0));
}

#[test]
fn attributes() {
    let m = load("M48\n; #@! TF.FileFunction,NonPlated,1,2,NPTH\nMETRIC\nT1C1.0\n%\nT1\nX1.0Y2.0\nM30\n");
    assert_eq!((m.kind, m.kind_guessed), (Kind::UnplatedDrill, false));
    let m = load("M48\n;TYPE=PLATED\nMETRIC\nT1C1.0\n%\nT1\nX1.0Y2.0\nM30\n");
    assert_eq!(m.kind, Kind::PlatedDrill);
}

#[test]
fn repeated_holes_belong_to_their_tool() {
    // The 11th tool has the color of the first one.
    let tools: String = (1..=11).map(|n| format!("T{n}C{n}.0\n")).collect();
    let m = load(&format!("M48\nMETRIC\n{tools}%\nT1\nX0.Y0.\nT11\nM25\nX5.Y5.\nM01\nM02X10.Y0.\nM08\nM30\n"));
    let holes: Vec<_> = m.tools.iter().map(|t| (t.number, t.holes)).collect();
    assert_eq!(holes, [(1, 1), (11, 2)]);
}

#[test]
fn hole_in_the_line_of_its_tool() {
    let m = load("\u{feff}M48\nMETRIC\nT1C1.0\nT2C2.0\n%\nT1X1.Y1.\nT2X5.Y1.\nX9.\nM30\n");
    let holes: Vec<_> = m.tools.iter().map(|t| (t.number, t.holes)).collect();
    assert_eq!(holes, [(1, 1), (2, 2)]);
}

#[test]
fn tools_in_comments() {
    // Allegro
    let m = load(";LEADER: 12\n;T01 Holesize 1. = 40.000000 Tolerance = +0.000000/-0.000000 PLATED MILS Quantity = 2\n\
        ;   Holesize 2. = 100.0 Tolerance = +0.0/-0.0 NON_PLATED MILS Quantity = 1\n%\nG90\nT01\nX010000Y000000\nX020000Y000125\nT02\nX010000Y010000\nM30\n");
    let tools: Vec<_> = m.tools.iter().map(|t| (t.number, (t.diameter * 1000.0).round(), t.holes)).collect();
    assert_eq!(tools, [(1, 1016.0, 2), (2, 2540.0, 1)]);
    assert_eq!(m.note, "");
    near(m.size[0], 25.4 + 1.016 / 2.0 + 2.54 / 2.0, 0.002);
}

#[test]
fn number_formats_from_the_lengths() {
    let width = |header: &str, numbers: [&str; 2]| {
        let m = load(&format!("M48\n{header}\nT1C0.1\n%\nT1\nX{}Y0\nX{}Y0\nM30\n", numbers[0], numbers[1]));
        (m.size[0] - m.tools[0].diameter, m.note)
    };
    // All with the same length: no zeros are omitted.
    for (header, numbers, wanted) in [
        ("INCH", ["001250", "021250"], 50.8),
        ("INCH", ["00125000", "00325000"], 50.8),
        ("METRIC", ["001250", "021250"], 20.0),
        ("METRIC,0000.00", ["001250", "003250"], 20.0),
        ("; Format  : 2.4 / Absolute / MM / Leading\nMETRIC,TZ", ["1250", "201250"], 20.0),
        // Different lengths with leading zeros: the trailing ones are omitted.
        ("INCH", ["01", "0301"], 2.01 * 25.4),
        ("INCH", ["010", "03"], 50.8),
    ] {
        near(width(header, numbers).0, wanted, 0.002);
    }
    assert_eq!(width("METRIC,0000.00", ["001250", "003250"]).1, "");
    assert!(width("INCH", ["00125000", "00325000"]).1.contains("3.5"));
}
