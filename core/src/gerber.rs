//! Reads Gerber: RS-274X with the attributes of X2, and old commands.

use crate::aperture::{Aperture, Macro};
use crate::clock::Clock;
use crate::layer::Kind;
use crate::model::{LoadOptions, Result};
use crate::notes::Notes;
use crate::shape::{self, Contour, Point, Stream, Transform};
use std::collections::{BTreeSet, HashMap};
use std::f64::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

const INCH: f64 = 25.4;
/// Millimeters. Nothing real is that far away, and it keeps the math safe.
const FARTHEST: f64 = 1e6;
const MAX_NESTING: usize = 16;
/// Lines of a macro. Real ones have a few dozen.
const MAX_MACRO: usize = 20_000;
/// The width of lines whose aperture is missing.
const UNKNOWN_WIDTH: f64 = 0.1;

#[derive(Clone, Copy, PartialEq)]
enum Plot {
    Line,
    Clockwise,
    Counterclockwise,
}

#[derive(Clone, Copy)]
struct Digits {
    integer: usize,
    decimal: usize,
}

/// What was opened with SR or AB, and is not closed yet.
enum Open {
    Repeat { x: usize, y: usize, dx: f64, dy: f64 },
    Block(u32),
}

pub struct Layer {
    pub stream: Stream,
    pub function: Option<Kind>,
    pub metric: bool,
    pub flashes: usize,
    pub strokes: usize,
    pub regions: usize,
}

struct Reader<'a> {
    clock: &'a Clock<'a>,
    notes: &'a mut Notes,
    /// What still may be painted.
    budget: usize,
    /// The image is at the bottom, with open blocks above it.
    streams: Vec<Stream>,
    open: Vec<Open>,

    unit: Option<f64>,
    digits: Option<[Digits; 2]>,
    trailing_omitted: bool,
    incremental: bool,
    apertures: HashMap<u32, Rc<Aperture>>,
    macros: HashMap<String, Macro>,
    current: Option<(u32, Rc<Aperture>)>,
    missing: BTreeSet<u32>,
    unknown: BTreeSet<String>,

    at: Point,
    plot: Plot,
    /// None: the file did not choose G74 or G75.
    single_quadrant: Option<bool>,
    operation: u32,
    dark: bool,
    mirror: (bool, bool),
    rotation: f64,
    scale: f64,
    region: Option<Contour>,

    negative: bool,
    swap_axes: bool,
    image_mirror: (bool, bool),
    image_offset: Point,
    image_scale: Point,
    image_rotation: f64,

    function: Option<Kind>,
    flashes: usize,
    strokes: usize,
    regions: usize,
    ended: bool,
}

pub fn read(data: &[u8], options: &LoadOptions, clock: &Clock, notes: &mut Notes) -> Result<Layer> {
    let mut r = Reader {
        clock,
        notes,
        budget: options.max_pieces,
        streams: vec![Stream::default()],
        open: vec![],
        unit: None,
        digits: None,
        trailing_omitted: false,
        incremental: false,
        apertures: HashMap::new(),
        macros: HashMap::new(),
        current: None,
        missing: BTreeSet::new(),
        unknown: BTreeSet::new(),
        at: [0.0; 2],
        plot: Plot::Line,
        single_quadrant: None,
        operation: 0,
        dark: true,
        mirror: (false, false),
        rotation: 0.0,
        scale: 1.0,
        region: None,
        negative: false,
        swap_axes: false,
        image_mirror: (false, false),
        image_offset: [0.0; 2],
        image_scale: [1.0; 2],
        image_rotation: 0.0,
        function: None,
        flashes: 0,
        strokes: 0,
        regions: 0,
        ended: false,
    };
    r.run(data);
    let layer = r.finish();
    clock.result()?;
    Ok(layer)
}

impl Reader<'_> {
    fn run(&mut self, data: &[u8]) {
        let mut at = 0;
        let mut count = 0u32;
        let clean = |bytes: &[u8]| -> String {
            // The old and the new encoding agree on everything but text for people.
            String::from_utf8_lossy(bytes).chars().filter(|c| !c.is_control()).collect()
        };
        while at < data.len() && !self.ended {
            count += 1;
            if self.clock.stopped() || (count.is_multiple_of(256) && self.clock.stop()) {
                return;
            }
            if self.budget == 0 {
                self.notes.add("The file is very detailed. Only a part is shown.", "Dosya çok ayrıntılı. Yalnızca bir bölümü gösteriliyor.");
                return;
            }
            let rest = &data[at..];
            if rest[0].is_ascii_whitespace() || rest[0] == b'*' || rest[0].is_ascii_control() {
                at += 1;
            } else if rest[0] == b'%' {
                let end = rest[1..].iter().position(|&c| c == b'%').map_or(rest.len(), |n| n + 1);
                self.extended(rest[1..end].split(|&c| c == b'*').map(clean));
                at += end + 1;
            } else {
                // A % here means that the * is missing. Comments may contain one, but not at the start of a line.
                let comment = is_comment(rest);
                let ends = |i: usize| rest[i] == b'*' || (rest[i] == b'%' && (!comment || matches!(rest[i - 1], b'\n' | b'\r')));
                let end = (1..rest.len()).find(|&i| ends(i)).unwrap_or(rest.len());
                let text = clean(&rest[..end]);
                if comment {
                    self.comment(text[1..].trim_start_matches(['0', '4']));
                } else {
                    self.command(&text);
                }
                at += end + usize::from(rest.get(end) == Some(&b'*'));
            }
        }
        if !self.ended {
            self.notes.add("The file has no end mark, so a part may be missing.", "Dosyada bitiş işareti yok, bir bölümü eksik olabilir.");
        }
    }

    fn unit(&mut self) -> f64 {
        *self.unit.get_or_insert_with(|| {
            self.notes.add("The file does not name its unit; inches are assumed.", "Dosyada birim yazmıyor; inç varsayıldı.");
            INCH
        })
    }

    // Function codes

    fn command(&mut self, text: &str) {
        let bytes = text.as_bytes();
        let mut at = 0;
        let mut to: [Option<f64>; 2] = [None; 2];
        let mut center: [Option<f64>; 2] = [None; 2];
        let mut operation = None;
        while at < bytes.len() {
            let letter = bytes[at].to_ascii_uppercase();
            at += 1;
            if letter == b' ' {
                continue;
            }
            if !letter.is_ascii() {
                self.unsupported(&text.chars().take(12).collect::<String>());
                return;
            }
            let start = at;
            while at < bytes.len() && matches!(bytes[at], b'0'..=b'9' | b'+' | b'-' | b'.' | b' ') {
                at += 1;
            }
            let number = text[start..at].trim();
            let code = || number.parse::<u32>().ok();
            match letter {
                b'G' => match code() {
                    Some(4) => {
                        // After other codes
                        self.comment(&text[at..]);
                        return;
                    }
                    Some(n) => self.general(n),
                    None => self.unsupported(&format!("G{number}")),
                },
                b'D' => match code() {
                    Some(n @ 1..=3) => operation = Some(n),
                    Some(n) if n >= 10 => self.select(n),
                    _ => self.unsupported(&format!("D{number}")),
                },
                b'M' => {
                    if let Some(0 | 2) = code() {
                        self.ended = true;
                    }
                }
                b'X' | b'Y' => to[usize::from(letter == b'Y')] = self.coordinate(number, usize::from(letter == b'Y')),
                b'I' | b'J' => center[usize::from(letter == b'J')] = self.coordinate(number, usize::from(letter == b'J')),
                b'N' => {}
                _ => {
                    self.unsupported(&text.chars().take(12).collect::<String>());
                    return;
                }
            }
        }
        if operation.is_none() && to == [None; 2] && center == [None; 2] {
            return;
        }
        // A missing code repeats the last one.
        self.operation = operation.unwrap_or(self.operation);
        self.operate(to, center);
    }

    fn unsupported(&mut self, text: &str) {
        if self.unknown.len() < 5 {
            self.unknown.insert(text.trim().into());
        }
    }

    fn general(&mut self, code: u32) {
        match code {
            1 | 10 | 11 | 12 => self.plot = Plot::Line,
            2 => self.plot = Plot::Clockwise,
            3 => self.plot = Plot::Counterclockwise,
            36 => {
                self.close_contour();
                self.region = Some(vec![]);
            }
            37 => {
                self.close_contour();
                self.region = None;
            }
            54 | 55 | 0 => {} // announce an aperture or a flash
            70 => self.unit = Some(INCH),
            71 => self.unit = Some(1.0),
            74 => self.single_quadrant = Some(true),
            75 => self.single_quadrant = Some(false),
            90 => self.incremental = false,
            91 => self.incremental = true,
            n => self.unsupported(&format!("G{n:02}")),
        }
    }

    /// Coordinates in millimeters.
    fn coordinate(&mut self, text: &str, axis: usize) -> Option<f64> {
        let unit = self.unit();
        let digits = match self.digits {
            Some(d) => d[axis],
            None => {
                let d = Digits { integer: 2, decimal: if unit == INCH { 4 } else { 5 } };
                self.notes.add(
                    &format!("The file does not name its number format; {}.{} was guessed.", d.integer, d.decimal),
                    &format!("Dosyada sayı biçimi yazmıyor; {}.{} tahmin edildi.", d.integer, d.decimal),
                );
                self.digits = Some([d; 2]);
                d
            }
        };
        let value = parse_coordinate(text, digits.integer, digits.decimal, self.trailing_omitted)? * unit;
        Some(value.clamp(-FARTHEST, FARTHEST))
    }

    fn operate(&mut self, to: [Option<f64>; 2], center: [Option<f64>; 2]) {
        let from = self.at;
        let mut target = from;
        for k in 0..2 {
            if let Some(v) = to[k] {
                target[k] = if self.incremental { from[k] + v } else { v }.clamp(-FARTHEST, FARTHEST);
            }
        }
        match self.operation {
            1 => {
                let path = self.path(from, target, center);
                if self.region.is_some() {
                    self.budget = self.budget.saturating_sub(path.len());
                    if let Some(contour) = &mut self.region {
                        if contour.is_empty() {
                            contour.push(from);
                        }
                        contour.extend(path);
                    }
                } else {
                    self.draw(from, &path);
                }
            }
            2 => self.close_contour(),
            3 if self.region.is_some() => self.unsupported("D03 (G36)"),
            3 => self.flash(target),
            _ => self.unsupported("X/Y"),
        }
        self.at = target;
    }

    /// The points after the start.
    fn path(&mut self, from: Point, to: Point, center: [Option<f64>; 2]) -> Vec<Point> {
        if self.plot == Plot::Line {
            return vec![to];
        }
        let clockwise = self.plot == Plot::Clockwise;
        let offset = center.map(|c| c.unwrap_or(0.0));
        if offset == [0.0; 2] {
            return vec![to];
        }
        let sweep_around = |c: Point| {
            let start = (from[1] - c[1]).atan2(from[0] - c[0]);
            let end = (to[1] - c[1]).atan2(to[0] - c[0]);
            if clockwise {
                -(start - end).rem_euclid(TAU)
            } else {
                (end - start).rem_euclid(TAU)
            }
        };
        // In single quadrant mode the offset has no sign: look for the center that
        // fits both ends and turns by at most a right angle.
        let single = || {
            let mut best: Option<(f64, Point, f64)> = None;
            for (sx, sy) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                let c = [from[0] + sx * offset[0].abs(), from[1] + sy * offset[1].abs()];
                let mut sweep = sweep_around(c);
                if sweep.abs() > TAU - 1e-3 {
                    sweep = 0.0;
                }
                let error = ((from[0] - c[0]).hypot(from[1] - c[1]) - (to[0] - c[0]).hypot(to[1] - c[1])).abs();
                if sweep.abs() <= FRAC_PI_2 + 0.02 && best.is_none_or(|b| error < b.0) {
                    best = Some((error, c, sweep));
                }
            }
            best.filter(|b| b.0 <= offset[0].hypot(offset[1]) * 0.1 + 0.01)
        };
        let is_single = self.single_quadrant.unwrap_or_else(|| offset.iter().all(|&c| c >= 0.0) && from != to && single().is_some());
        if is_single {
            if from == to {
                return vec![to];
            }
            return match single() {
                Some((_, c, sweep)) => shape::arc(from, to, c, sweep),
                None => {
                    self.notes.add("Some arcs are damaged and are drawn as lines.", "Bazı yaylar bozuk, düz çizgi olarak çizildi.");
                    vec![to]
                }
            };
        }
        let c = [from[0] + offset[0], from[1] + offset[1]];
        let sweep = if from == to { if clockwise { -TAU } else { TAU } } else { sweep_around(c) };
        shape::arc(from, to, c, sweep)
    }

    fn select(&mut self, code: u32) {
        let aperture = self.apertures.get(&code).cloned().unwrap_or_else(|| {
            if self.missing.len() < 1000 {
                self.missing.insert(code);
            }
            Rc::new(Aperture::round(UNKNOWN_WIDTH, 0.0))
        });
        self.current = Some((code, aperture));
    }

    fn aperture(&mut self) -> Rc<Aperture> {
        if self.current.is_none() {
            self.notes.add("Some lines have no aperture; they are drawn thin.", "Bazı çizgilerin açıklığı (aperture) yok; ince çizildi.");
            self.current = Some((0, Rc::new(Aperture::round(UNKNOWN_WIDTH, 0.0))));
        }
        self.current.as_ref().map(|c| c.1.clone()).unwrap_or_default()
    }

    fn stream(&mut self) -> &mut Stream {
        if self.streams.is_empty() {
            self.streams.push(Stream::default());
        }
        let last = self.streams.len() - 1;
        &mut self.streams[last]
    }

    fn draw(&mut self, from: Point, path: &[Point]) {
        let aperture = self.aperture();
        if aperture.is_block {
            self.notes.add("A block aperture can't draw lines; they are left out.", "Blok açıklık çizgi çizemez; bu çizgiler atlandı.");
            return;
        }
        self.strokes += 1;
        let t = Transform::new(self.mirror.0, self.mirror.1, self.rotation, self.scale);
        let dark = self.dark;
        let mut a = from;
        for &b in path {
            if self.budget == 0 {
                return;
            }
            if let Some(d) = aperture.circle {
                let radius = d / 2.0 * self.scale;
                self.stream().stroke(a, b, radius, dark, 0);
                self.budget -= 1;
            } else {
                let area = aperture.sweep(a, b, &t);
                self.budget = self.budget.saturating_sub(area.len() * 2);
                self.stream().convex(&area, dark);
                if let (true, Some(width)) = (dark, aperture.width()) {
                    self.budget = self.budget.saturating_sub(1);
                    let width = width * self.scale;
                    self.stream().hairline(a, b, width);
                }
            }
            a = b;
        }
    }

    fn flash(&mut self, at: Point) {
        let aperture = self.aperture();
        self.flashes += 1;
        let t = Transform { t: at, ..Transform::new(self.mirror.0, self.mirror.1, self.rotation, self.scale) };
        let invert = !self.dark;
        self.paste(&aperture.stream, &t, invert);
    }

    /// Returns false when nothing more fits.
    fn paste(&mut self, stream: &Stream, t: &Transform, invert: bool) -> bool {
        if stream.len() > self.budget {
            self.budget = 0;
            return false;
        }
        self.budget -= stream.len();
        self.stream().append(stream, t, invert);
        true
    }

    fn close_contour(&mut self) {
        let Some(contour) = self.region.as_mut().map(std::mem::take) else { return };
        if contour.len() < 3 {
            return;
        }
        self.regions += 1;
        let dark = self.dark;
        self.budget = self.budget.saturating_sub(contour.len());
        if self.clock.stop() {
            return;
        }
        if dark {
            let before = self.stream().len();
            self.stream().thin_edges(&contour);
            let added = self.stream().len() - before;
            self.budget = self.budget.saturating_sub(added);
        }
        if shape::is_tangled(&contour, self.clock) {
            self.notes.add("Some areas cross themselves too often; only their edge is drawn.", "Bazı alanlar kendini çok fazla kesiyor; yalnızca kenarları çizildi.");
            let count = contour.len().min(self.budget);
            for side in contour.windows(2).take(count) {
                self.stream().stroke(side[0], side[1], 0.0, dark, 0);
            }
            self.budget -= count;
            return;
        }
        if !self.stream().area(&[contour], dark) {
            self.notes.add("Some areas are damaged and are left out.", "Bazı alanlar bozuk, atlandı.");
        }
    }

    fn comment(&mut self, text: &str) {
        // The X2 attributes of files that also old programs can read.
        if let Some(attribute) = text.trim_start().strip_prefix("#@!") {
            self.attribute(attribute.trim().trim_matches('%'));
        }
    }

    fn attribute(&mut self, text: &str) {
        let mut values = text.split(',').map(str::trim);
        if values.next() == Some("TF.FileFunction") {
            self.function = Kind::from_file_function(&values.collect::<Vec<_>>()).or(self.function);
        }
    }

    // Extended codes

    fn extended(&mut self, parts: impl Iterator<Item = String>) {
        let mut parts = parts.map(|p| p.trim().to_string()).filter(|p| !p.is_empty());
        let mut count = 0u32;
        while let Some(text) = parts.next() {
            let text = text.as_str();
            count += 1;
            if self.budget == 0 || self.clock.stopped() || (count.is_multiple_of(256) && self.clock.stop()) {
                return;
            }
            let (Some(code), Some(rest)) = (text.get(..2), text.get(2..)) else {
                self.command(text);
                continue;
            };
            match code {
                "AM" => {
                    let body: Vec<String> = parts.by_ref().take(MAX_MACRO).collect();
                    if body.len() == MAX_MACRO {
                        self.unsupported(&format!("AM{}", rest.chars().take(10).collect::<String>()));
                    }
                    self.budget -= 1;
                    self.macros.insert(rest.trim().into(), Macro::new(body));
                    return;
                }
                "AD" => self.define(rest),
                "FS" => self.format(rest),
                "MO" => match rest.trim() {
                    "MM" => self.unit = Some(1.0),
                    "IN" => self.unit = Some(INCH),
                    _ => self.unsupported(text),
                },
                "LP" => self.dark = !rest.trim().eq_ignore_ascii_case("C"),
                "LM" => self.mirror = (rest.contains('X'), rest.contains('Y')),
                "LR" => self.rotation = number(rest).unwrap_or(0.0),
                "LS" => self.scale = number(rest).filter(|s| *s > 0.0 && *s < 1e4).unwrap_or(1.0),
                "SR" => self.step_and_repeat(rest),
                "AB" => self.block(rest),
                "TF" => self.attribute(text),
                "TA" | "TO" | "TD" | "LN" | "IN" | "IC" | "IJ" | "IO" | "PF" => {} // names, character sets, and positions on film
                "IP" => self.negative = rest.trim() == "NEG",
                "AS" => self.swap_axes = rest.trim() == "AYBX",
                "MI" => self.image_mirror = (value_after(rest, 'A') == Some(1.0), value_after(rest, 'B') == Some(1.0)),
                "OF" => {
                    let unit = self.unit();
                    self.image_offset = ['A', 'B'].map(|c| (value_after(rest, c).unwrap_or(0.0) * unit).clamp(-FARTHEST, FARTHEST));
                }
                "SF" => self.image_scale = ['A', 'B'].map(|c| value_after(rest, c).filter(|s| *s > 0.0 && *s < 1e4).unwrap_or(1.0)),
                "IR" => self.image_rotation = number(rest).unwrap_or(0.0),
                _ if text.starts_with(['G', 'D', 'X', 'Y', 'M']) => self.command(text),
                _ => self.unsupported(code),
            }
        }
    }

    fn format(&mut self, text: &str) {
        let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let options = text.split(['X', 'Y']).next().unwrap_or("");
        self.trailing_omitted = options.contains('T');
        self.incremental = options.contains('I');
        let digits = |axis: char| {
            let (_, rest) = text.split_once(axis)?;
            let d: Vec<usize> = rest.chars().map_while(|c| c.to_digit(10)).take(2).map(|d| d as usize).collect();
            (d.len() == 2).then(|| Digits { integer: d[0], decimal: d[1] })
        };
        match (digits('X'), digits('Y')) {
            (Some(x), y) => self.digits = Some([x, y.unwrap_or(x)]),
            _ => self.unsupported("FS"),
        }
    }

    fn define(&mut self, text: &str) {
        let text = text.trim().trim_start_matches('D');
        let length = text.bytes().take_while(u8::is_ascii_digit).count();
        let (Ok(code), rest) = (text[..length].parse::<u32>(), &text[length..]) else {
            self.unsupported("AD");
            return;
        };
        let (name, values) = rest.split_once(',').unwrap_or((rest, ""));
        let name = name.trim();
        let values: Vec<f64> =
            if values.trim().is_empty() { vec![] } else { values.split(['X', 'x']).map(|v| number(v).unwrap_or(0.0)).collect() };
        let unit = self.unit();
        let aperture = if let (&[template @ (b'C' | b'R' | b'O' | b'P')], false) = (name.as_bytes(), self.macros.contains_key(name)) {
            Aperture::standard(template, &values, unit)
        } else if let Some(m) = self.macros.get(name) {
            let (aperture, ok) = m.build(&values, unit, self.clock);
            if !ok {
                self.notes.add(
                    &format!("Parts of the aperture macro “{name}” are not understood."),
                    &format!("“{name}” açıklık makrosunun bir bölümü anlaşılamadı."),
                );
            }
            Some(aperture)
        } else {
            None
        };
        match aperture {
            Some(a) => {
                self.budget = self.budget.saturating_sub(a.stream.len() + a.hull.len() + 1);
                self.missing.remove(&code);
                self.apertures.insert(code, Rc::new(a));
            }
            None => self.unsupported(&format!("AD{text}")),
        }
    }

    fn step_and_repeat(&mut self, text: &str) {
        // A new one also ends the one before.
        if matches!(self.open.last(), Some(Open::Repeat { .. })) {
            self.close();
        }
        if text.trim().is_empty() {
            return;
        }
        let unit = self.unit();
        let count = |c| value_after(text, c).unwrap_or(1.0).clamp(1.0, 1e6) as usize;
        let step = |c| (value_after(text, c).unwrap_or(0.0) * unit).clamp(-FARTHEST, FARTHEST);
        let (x, y) = (count('X'), count('Y'));
        if x * y > 1 {
            self.enter(Open::Repeat { x, y, dx: step('I'), dy: step('J') });
        }
    }

    fn block(&mut self, text: &str) {
        match number(text.trim().trim_start_matches('D')) {
            Some(code) => self.enter(Open::Block(code as u32)),
            None => {
                if self.open.iter().any(|o| matches!(o, Open::Block(_))) {
                    while !matches!(self.close(), Some(Open::Block(_)) | None) {}
                }
            }
        }
    }

    fn enter(&mut self, what: Open) {
        if self.open.len() >= MAX_NESTING {
            self.notes.add("Blocks are nested too deeply; a part is left out.", "İç içe blok sayısı çok fazla; bir bölümü atlandı.");
            return;
        }
        self.open.push(what);
        self.streams.push(Stream::default());
    }

    fn close(&mut self) -> Option<Open> {
        let what = self.open.pop()?;
        let content = self.streams.pop().unwrap_or_default();
        match what {
            Open::Block(code) => {
                self.missing.remove(&code);
                self.apertures.insert(code, Rc::new(Aperture::block(content)));
            }
            Open::Repeat { x, y, dx, dy } if !content.is_empty() => {
                'all: for i in 0..x {
                    for j in 0..y {
                        if !self.paste(&content, &Transform::offset([dx * i as f64, dy * j as f64]), false) {
                            break 'all;
                        }
                    }
                }
            }
            Open::Repeat { .. } => {}
        }
        Some(what)
    }

    fn finish(mut self) -> Layer {
        self.close_contour();
        while self.close().is_some() {}
        if self.clock.stopped() {
            self.notes.add("Reading took too long. Only a part is shown.", "Okuma çok uzun sürdü. Yalnızca bir bölümü gösteriliyor.");
        }
        if self.budget == 0 {
            self.notes.add("The file is very detailed. Only a part is shown.", "Dosya çok ayrıntılı. Yalnızca bir bölümü gösteriliyor.");
        }
        if !self.missing.is_empty() {
            let mut list = self.missing.iter().take(4).map(|n| format!("D{n}")).collect::<Vec<_>>().join(", ");
            if self.missing.len() > 4 {
                list += " …";
            }
            if self.apertures.is_empty() {
                self.notes.add(
                    "This is an old RS-274-D file without aperture sizes. Everything is drawn thin.",
                    "Bu, açıklık ölçüleri içermeyen eski bir RS-274-D dosyası. Her şey ince çizildi.",
                );
            } else {
                self.notes.add(
                    &format!("Apertures without a definition are drawn thin: {list}."),
                    &format!("Tanımı olmayan açıklıklar ince çizildi: {list}."),
                );
            }
        }
        if !self.unknown.is_empty() {
            let list = self.unknown.iter().cloned().collect::<Vec<_>>().join(", ");
            self.notes.add(&format!("Some commands are not supported: {list}."), &format!("Bazı komutlar desteklenmiyor: {list}."));
        }
        let mut stream = std::mem::take(self.stream());
        let t = self.image_transform();
        if self.negative || t != Transform::default() {
            let mut image = Stream::default();
            if let (true, Some([low, high])) = (self.negative, stream.bounds(true, true)) {
                let margin = (high[0] - low[0]).max(high[1] - low[1]) * 0.02;
                let corners = [
                    [low[0] - margin, low[1] - margin],
                    [high[0] + margin, low[1] - margin],
                    [high[0] + margin, high[1] + margin],
                    [low[0] - margin, high[1] + margin],
                ];
                image.convex(&corners.map(|p| t.apply(p)), true);
            }
            image.append(&stream, &t, self.negative);
            stream = image;
        }
        Layer {
            stream,
            function: self.function,
            metric: self.unit == Some(1.0),
            flashes: self.flashes,
            strokes: self.strokes,
            regions: self.regions,
        }
    }

    /// The old commands for the whole image: scale, mirror, swap, offset, rotate.
    fn image_transform(&self) -> Transform {
        let sx = if self.image_mirror.0 { -self.image_scale[0] } else { self.image_scale[0] };
        let sy = if self.image_mirror.1 { -self.image_scale[1] } else { self.image_scale[1] };
        let m = if self.swap_axes { [[0.0, sy], [sx, 0.0]] } else { [[sx, 0.0], [0.0, sy]] };
        let (s, c) = shape::sin_cos_degrees(self.image_rotation);
        let turn = |p: Point| [c * p[0] - s * p[1], s * p[0] + c * p[1]];
        let (x, y) = (turn([m[0][0], m[1][0]]), turn([m[0][1], m[1][1]]));
        Transform { m: [[x[0], y[0]], [x[1], y[1]]], t: turn(self.image_offset) }
    }
}

/// G04 or G4
fn is_comment(text: &[u8]) -> bool {
    let Some(rest) = text.strip_prefix(b"G").or(text.strip_prefix(b"g")) else { return false };
    let code = rest.strip_prefix(b"0").unwrap_or(rest);
    code.first() == Some(&b'4') && (code.len() < rest.len() || !code.get(1).is_some_and(u8::is_ascii_digit))
}

/// In units of the file. A decimal point is not allowed, but some programs write it.
pub fn parse_coordinate(text: &str, integer: usize, decimal: usize, trailing_omitted: bool) -> Option<f64> {
    if text.contains('.') {
        return number(text);
    }
    let (negative, digits) = match text.as_bytes().first()? {
        b'-' => (true, &text[1..]),
        b'+' => (false, &text[1..]),
        _ => (false, text),
    };
    if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let value = digits.parse::<f64>().ok()?;
    let shift = if trailing_omitted { digits.len() as i32 - integer as i32 } else { decimal as i32 };
    let value = value / 10f64.powi(shift);
    value.is_finite().then_some(if negative { -value } else { value })
}

fn number(text: &str) -> Option<f64> {
    text.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

/// The number after a letter, such as A in "A1.5B2".
fn value_after(text: &str, letter: char) -> Option<f64> {
    let (_, rest) = text.split_once(letter)?;
    let length = rest.bytes().take_while(|c| matches!(c, b'0'..=b'9' | b'+' | b'-' | b'.')).count();
    number(&rest[..length])
}

