//! Reads Excellon drill files and the dialects of common programs.

use crate::gerber::parse_coordinate;
use crate::layer::{Kind, TOOL_COLOR_COUNT};
use crate::model::{Error, LoadOptions, Result, Tool};
use crate::notes::Notes;
use crate::shape::{self, Point, Stream, Stroke};
use std::collections::{BTreeSet, HashMap};
use std::f64::consts::TAU;
use std::time::Instant;

const INCH: f64 = 25.4;
const FARTHEST: f64 = 1e6;
const UNKNOWN_DIAMETER: f64 = 0.3;

pub struct Drill {
    pub stream: Stream,
    pub function: Option<Kind>,
    pub metric: bool,
    pub tools: Vec<Tool>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Format {
    pub unit: f64,
    pub integer: usize,
    pub decimal: usize,
    pub trailing_omitted: bool,
    /// Numbers have a decimal point, so those without one are whole units.
    pub pointed: bool,
}

/// What the lines before the first hole, and comments, say about numbers.
#[derive(Default)]
struct Stated {
    unit: Option<f64>,
    digits: Option<(usize, usize)>,
    trailing_omitted: Option<bool>,
    function: Option<Kind>,
}
impl Stated {
    fn line(&mut self, line: &str) {
        if let Some(comment) = line.strip_prefix(';') {
            self.comment(comment);
            return;
        }
        let mut words = line.split(',').map(str::trim);
        match words.next().unwrap_or("") {
            "METRIC" | "M71" => self.unit = Some(1.0),
            "INCH" | "M72" => self.unit = Some(INCH),
            _ => return,
        }
        for word in words {
            match word {
                "LZ" => self.trailing_omitted = Some(true),
                "TZ" => self.trailing_omitted = Some(false),
                _ => {
                    if let Some((a, b)) = word.split_once('.') {
                        if !b.is_empty() && word.bytes().all(|c| c == b'0' || c == b'.') {
                            self.digits = Some((a.len(), b.len()));
                        }
                    }
                }
            }
        }
    }
    fn comment(&mut self, text: &str) {
        let text = text.trim();
        let pair = |t: &str| -> Option<(usize, usize)> {
            let (a, b) = t.trim().split_once([':', '.'])?;
            let digit = |s: &str| s.trim().parse::<usize>().ok().filter(|n| *n < 10);
            Some((digit(a)?, digit(b)?))
        };
        let lower = text.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("file_format=") {
            self.digits = pair(rest).or(self.digits);
        } else if let Some(rest) = lower.strip_prefix("format={") {
            self.digits = rest.split('/').next().and_then(pair).or(self.digits);
            if rest.contains("suppress leading") || rest.contains("keep zeros") {
                self.trailing_omitted = Some(false);
            } else if rest.contains("suppress trailing") {
                self.trailing_omitted = Some(true);
            }
        } else if let Some(rest) = text.strip_prefix("#@!") {
            let mut values = rest.trim().split(',').map(str::trim);
            // Comments were not changed to capital letters.
            if values.next() == Some("TF.FileFunction") {
                self.function = Kind::from_file_function(&values.collect::<Vec<_>>()).or(self.function);
            }
        } else if lower == "type=plated" {
            self.function = Some(Kind::PlatedDrill);
        } else if lower == "type=non_plated" {
            self.function = Some(Kind::UnplatedDrill);
        }
    }
}

/// Lines without spaces at the ends. Only comments keep their small letters.
fn lines(data: &[u8]) -> impl Iterator<Item = String> + '_ {
    data.split(|&c| c == b'\n' || c == b'\r').filter_map(|line| {
        let line = String::from_utf8_lossy(line);
        let line = line.trim_matches(|c: char| c.is_whitespace() || c.is_control());
        if line.is_empty() {
            None
        } else if line.starts_with(';') {
            Some(line.into())
        } else {
            Some(line.to_ascii_uppercase())
        }
    })
}

/// Letters with their numbers.
fn words(line: &str) -> Vec<(char, &str)> {
    let mut result = vec![];
    let mut rest = line;
    while let Some(letter) = rest.chars().next() {
        rest = &rest[letter.len_utf8()..];
        let end = rest.bytes().take_while(|c| matches!(c, b'0'..=b'9' | b'+' | b'-' | b'.')).count();
        if !letter.is_whitespace() {
            result.push((letter, &rest[..end]));
        }
        rest = &rest[end..];
    }
    result
}

fn find_format(data: &[u8], notes: &mut Notes, start: Instant, options: &LoadOptions) -> (Format, Option<Kind>) {
    let mut stated = Stated::default();
    let (mut diameters, mut implied, mut pointed) = ((f64::INFINITY, 0.0f64), false, false);
    let (mut leading, mut trailing, mut longest, mut largest) = (false, false, 0, 0.0f64);
    for (i, line) in lines(data).enumerate() {
        if i % 1024 == 0 && (start.elapsed() > options.max_time / 2 || (options.cancelled)()) {
            break;
        }
        stated.line(&line);
        if line.starts_with('T') {
            for (letter, text) in words(&line) {
                if let ('C', Some(d)) = (letter, text.parse::<f64>().ok().filter(|d| *d > 0.0)) {
                    diameters = (diameters.0.min(d), diameters.1.max(d));
                }
            }
        } else if line.starts_with(['X', 'Y', 'G']) {
            for (letter, text) in words(&line) {
                if !matches!(letter, 'X' | 'Y') || text.is_empty() {
                    continue;
                }
                if text.contains('.') {
                    pointed = true;
                    continue;
                }
                let digits = text.trim_start_matches(['+', '-']);
                if digits.bytes().all(|c| c == b'0') {
                    continue;
                }
                implied = true;
                leading |= digits.starts_with('0');
                trailing |= digits.ends_with('0');
                longest = longest.max(digits.len());
                largest = largest.max(digits.parse().unwrap_or(0.0));
            }
        }
    }
    let unit = stated.unit.unwrap_or_else(|| {
        // Drills are rarely thinner than 0.1 mm or thicker than a quarter inch.
        let unit = if diameters.1 > 0.3 || (diameters.1 > 0.0 && diameters.0 >= 0.1) { 1.0 } else { INCH };
        let (en, tr) = if unit == 1.0 { ("millimeters", "milimetre") } else { ("inches", "inç") };
        notes.add(&format!("The file does not name its unit; {en} were guessed."), &format!("Dosyada birim yazmıyor; {tr} tahmin edildi."));
        unit
    });
    let trailing_omitted = stated.trailing_omitted.unwrap_or(leading && !trailing);
    let inch = unit == INCH;
    let (integer, decimal) = stated.digits.unwrap_or_else(|| {
        if inch {
            return (2, 4);
        }
        // 000.000 is usual, but some programs write more digits.
        let mut decimal = 3;
        while !trailing_omitted && decimal < 6 && largest / 10f64.powi(decimal) > 1000.0 {
            decimal += 1;
        }
        (3, decimal as usize)
    });
    // For inches there is only one common format, 2.4.
    if implied && !pointed && (stated.trailing_omitted.is_none() || (stated.digits.is_none() && !inch)) {
        let (en, tr) = if trailing_omitted { ("trailing", "sondaki") } else { ("leading", "baştaki") };
        notes.add(
            &format!("The file does not fully name its number format; {integer}.{decimal} without {en} zeros was guessed. Check the size."),
            &format!("Dosyada sayı biçimi tam yazmıyor; {integer}.{decimal}, {tr} sıfırlar yok diye tahmin edildi. Ölçüyü kontrol edin."),
        );
    }
    (Format { unit, integer, decimal, trailing_omitted, pointed }, stated.function)
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Drill,
    Move,
    Line,
    Clockwise,
    Counterclockwise,
}

struct Reader<'a> {
    notes: &'a mut Notes,
    format: Format,
    stream: Stream,
    tools: Vec<Tool>,
    known: HashMap<u32, usize>,
    current: Option<usize>,
    at: Point,
    zero: Point,
    incremental: bool,
    mode: Mode,
    /// For routing: the tool is in the board. None until the file says it.
    down: Option<bool>,
    slot_open: bool,
    /// Where a pattern to be repeated starts and ends, and how far it was moved.
    pattern: Option<(usize, Option<usize>, Point)>,
    unknown: BTreeSet<String>,
    budget: usize,
}

pub fn read(data: &[u8], options: &LoadOptions, start: Instant, notes: &mut Notes) -> Result<Drill> {
    let (format, function) = find_format(data, notes, start, options);
    let mut r = Reader {
        notes,
        format,
        stream: Stream::default(),
        tools: vec![],
        known: HashMap::new(),
        current: None,
        at: [0.0; 2],
        zero: [0.0; 2],
        incremental: false,
        mode: Mode::Drill,
        down: None,
        slot_open: false,
        pattern: None,
        unknown: BTreeSet::new(),
        budget: options.max_pieces,
    };
    let (mut header, mut ended) = (false, false);
    for (i, line) in lines(data).enumerate() {
        if i % 256 == 0 {
            if (options.cancelled)() {
                return Err(Error::Cancelled);
            }
            if start.elapsed() > options.max_time {
                r.notes.add("Reading took too long. Only a part is shown.", "Okuma çok uzun sürdü. Yalnızca bir bölümü gösteriliyor.");
                ended = true;
                break;
            }
        }
        if r.budget == 0 {
            r.notes.add("The file is very detailed. Only a part is shown.", "Dosya çok ayrıntılı. Yalnızca bir bölümü gösteriliyor.");
            ended = true;
            break;
        }
        if line.starts_with(';') {
            continue;
        }
        let first = line.split(',').next().unwrap_or("").trim();
        match first {
            "M48" => header = true,
            "%" | "M95" => header = false,
            "M30" => {
                ended = true;
                break;
            }
            "METRIC" | "M71" => r.format.unit = 1.0,
            "INCH" | "M72" => r.format.unit = INCH,
            "ICI" => r.incremental = line.ends_with("ON"),
            _ if line.starts_with('T') && !line.starts_with("TC") => r.tool(&line, header),
            _ if header => {} // settings of the machine
            _ => {
                if r.command(&line) {
                    ended = true;
                    break;
                }
            }
        }
    }
    if !ended {
        r.notes.add("The file has no end mark, so a part may be missing.", "Dosyada bitiş işareti yok, bir bölümü eksik olabilir.");
    }
    if !r.unknown.is_empty() {
        let list = r.unknown.iter().cloned().collect::<Vec<_>>().join(", ");
        r.notes.add(&format!("Some commands are not supported: {list}."), &format!("Bazı komutlar desteklenmiyor: {list}."));
    }
    let mut tools: Vec<Tool> = r.tools.into_iter().filter(|t| t.holes + t.slots > 0).collect();
    if tools.iter().any(|t| t.diameter == 0.0) {
        r.notes.add("The file does not state every tool size; those holes are drawn 0.3 mm wide.", "Dosyada bazı takım çapları yok; o delikler 0,3 mm çizildi.");
    }
    tools.sort_by_key(|t| t.number);
    Ok(Drill { stream: r.stream, function, metric: r.format.unit == 1.0, tools })
}

impl Reader<'_> {
    fn tool(&mut self, line: &str, header: bool) {
        let words = words(line);
        let Some(mut number) = words.first().and_then(|w| w.1.parse::<u32>().ok()) else { return };
        let digits = words[0].1.len();
        // Four digits: the number of the tool, and of its compensation.
        if digits == 4 && !self.known.contains_key(&number) && number >= 100 {
            number /= 100;
        }
        let diameter = words.iter().find(|w| w.0 == 'C').and_then(|w| w.1.parse::<f64>().ok());
        let diameter = diameter.map(|d| d * self.format.unit).filter(|d| *d > 0.0 && *d < 1000.0);
        if number == 0 && diameter.is_none() {
            self.current = None; // put the tool away
            return;
        }
        let index = *self.known.entry(number).or_insert_with(|| {
            let color = (self.tools.len() % TOOL_COLOR_COUNT) as u32 + 1;
            self.tools.push(Tool { number, color, ..Tool::default() });
            self.tools.len() - 1
        });
        if let Some(d) = diameter {
            self.tools[index].diameter = d;
        }
        if !header {
            self.current = Some(index);
            self.slot_open = false;
        }
    }

    fn coordinate(&self, text: &str) -> Option<f64> {
        let f = &self.format;
        let (integer, decimal, trailing_omitted) = if f.pointed { (0, 0, false) } else { (f.integer, f.decimal, f.trailing_omitted) };
        let v = parse_coordinate(text, integer, decimal, trailing_omitted)?;
        Some((v * self.format.unit).clamp(-FARTHEST, FARTHEST))
    }

    fn moved(&self, from: Point, to: [Option<f64>; 2], incremental: bool) -> Point {
        [0, 1].map(|k| match to[k] {
            Some(v) if incremental => from[k] + v,
            Some(v) => v + self.zero[k],
            None => from[k],
        })
    }

    fn unsupported(&mut self, text: &str) {
        if self.unknown.len() < 5 {
            self.unknown.insert(text.chars().take(12).collect());
        }
    }

    /// Returns true at the end of the program.
    fn command(&mut self, line: &str) -> bool {
        let mut to: [Option<f64>; 2] = [None; 2];
        let mut slot_from = None;
        let mut center = None;
        let mut radius = None;
        let mut repeat = None;
        let mut setting_zero = false;
        for (letter, text) in words(line) {
            let code = text.parse::<u32>().ok();
            match (letter, code) {
                ('X', _) => to[0] = self.coordinate(text),
                ('Y', _) => to[1] = self.coordinate(text),
                ('I', _) => center.get_or_insert([0.0; 2])[0] = self.coordinate(text).unwrap_or(0.0),
                ('J', _) => center.get_or_insert([0.0; 2])[1] = self.coordinate(text).unwrap_or(0.0),
                ('A', _) => radius = self.coordinate(text),
                ('R', Some(n)) => repeat = Some(n.min(100_000)),
                ('G', Some(85)) => slot_from = Some(self.moved(self.at, std::mem::take(&mut to), self.incremental)),
                ('G', Some(0)) => {
                    self.mode = Mode::Move;
                    self.slot_open = false;
                }
                ('G', Some(1)) => self.mode = Mode::Line,
                ('G', Some(2)) => self.mode = Mode::Clockwise,
                ('G', Some(3)) => self.mode = Mode::Counterclockwise,
                ('G', Some(5 | 81)) => self.mode = Mode::Drill,
                ('G', Some(90)) => self.incremental = false,
                ('G', Some(91)) => self.incremental = true,
                ('G', Some(92 | 93)) => setting_zero = true,
                ('G', Some(4 | 7 | 40..=42)) => {} // pauses, and compensation
                ('M', Some(15)) => {
                    self.down = Some(true);
                    self.slot_open = false;
                }
                ('M', Some(16 | 17)) => {
                    self.down = Some(false);
                    self.slot_open = false;
                }
                ('M', Some(25)) => self.pattern = Some((self.stream.strokes.len(), None, [0.0; 2])),
                ('M', Some(1)) => {
                    let end = self.stream.strokes.len();
                    if let Some(p) = &mut self.pattern {
                        p.1.get_or_insert(end);
                    }
                }
                ('M', Some(8)) => self.pattern = None,
                ('M', Some(2)) if line.contains(['X', 'Y']) && self.pattern.is_some() => {
                    let d: Vec<_> = words(line).into_iter().filter(|w| matches!(w.0, 'X' | 'Y')).collect();
                    let value = |axis| d.iter().find(|w| w.0 == axis).and_then(|w| self.coordinate(w.1)).unwrap_or(0.0);
                    let step = [value('X'), value('Y')];
                    if line.contains("M70") || line.contains("M80") || line.contains("M90") {
                        self.unsupported(line);
                    }
                    self.repeat_pattern(step);
                    return false;
                }
                ('M', Some(0 | 2 | 30)) => return true,
                ('M', Some(6 | 9 | 14 | 18 | 47 | 48 | 50 | 60 | 95 | 99)) | ('F' | 'S' | 'N' | 'H' | 'B' | 'Z' | '%', _) => {}
                ('M', Some(71)) => self.format.unit = 1.0,
                ('M', Some(72)) => self.format.unit = INCH,
                ('T', Some(_)) => {
                    let at = line.find('T').unwrap_or(0);
                    self.tool(&line[at..], false);
                }
                _ => {
                    self.unsupported(line);
                    return false;
                }
            }
        }
        if setting_zero {
            for k in 0..2 {
                self.zero[k] += to[k].unwrap_or(0.0);
            }
            return false;
        }
        if to == [None; 2] {
            return false;
        }
        if let Some(from) = slot_from {
            // The second position may leave out what stays the same.
            let end = self.moved(from, to, self.incremental);
            self.cut(from, &[end], true);
            self.at = end;
            return false;
        }
        if let Some(count) = repeat {
            for _ in 0..count {
                self.at = self.moved(self.at, to, true);
                self.hole();
            }
            return false;
        }
        let from = self.at;
        let end = self.moved(from, to, self.incremental).map(|c| c.clamp(-FARTHEST, FARTHEST));
        self.at = end;
        match self.mode {
            Mode::Drill => self.hole(),
            Mode::Move => {}
            _ if self.down == Some(false) => {}
            Mode::Line => {
                let new = !self.slot_open;
                self.cut(from, &[end], new);
            }
            mode => {
                let path = arc(from, end, center, radius, mode == Mode::Clockwise);
                let new = !self.slot_open;
                self.cut(from, &path, new);
            }
        }
        false
    }

    fn with_tool(&mut self) -> (usize, f64, u32) {
        if self.current.is_none() {
            // Holes before the first tool.
            let index = self.tools.iter().position(|t| t.number == 0).unwrap_or_else(|| {
                self.tools.push(Tool { color: 1, ..Tool::default() });
                self.tools.len() - 1
            });
            self.known.insert(0, index);
            self.current = Some(index);
        }
        let index = self.current.unwrap_or(0);
        let t = &self.tools[index];
        (index, if t.diameter > 0.0 { t.diameter } else { UNKNOWN_DIAMETER } / 2.0, t.color)
    }

    fn hole(&mut self) {
        if self.budget == 0 {
            return;
        }
        self.budget -= 1;
        let (index, radius, color) = self.with_tool();
        self.tools[index].holes += 1;
        self.stream.stroke(self.at, self.at, radius, true, color);
    }

    fn cut(&mut self, from: Point, path: &[Point], new: bool) {
        self.budget = self.budget.saturating_sub(path.len());
        let (index, radius, color) = self.with_tool();
        self.tools[index].slots += usize::from(new);
        self.slot_open = true;
        let mut a = from;
        for &b in path {
            self.stream.stroke(a, b, radius, true, color);
            a = b;
        }
    }

    fn repeat_pattern(&mut self, step: Point) {
        let Some((start, end, moved)) = &mut self.pattern else { return };
        let end = *end.get_or_insert(self.stream.strokes.len());
        for k in 0..2 {
            moved[k] += step[k];
        }
        let by = *moved;
        let pattern: Vec<Stroke> = self.stream.strokes.get(*start..end).unwrap_or_default().to_vec();
        if pattern.len() > self.budget {
            self.budget = 0;
            return;
        }
        self.budget -= pattern.len();
        let mut last = None;
        for s in pattern {
            let color = s.tag & 255;
            if let Some(tool) = self.tools.iter_mut().find(|t| t.color == color) {
                if s.a == s.b {
                    tool.holes += 1;
                } else if last != Some(s.a) {
                    tool.slots += 1;
                }
            }
            last = Some(s.b);
            let shifted = |p: Point| [p[0] + by[0], p[1] + by[1]];
            self.stream.stroke(shifted(s.a), shifted(s.b), s.radius, true, color);
        }
    }
}

/// With a center relative to the start, or a radius, which means the smaller arc.
fn arc(from: Point, to: Point, center: Option<Point>, radius: Option<f64>, clockwise: bool) -> Vec<Point> {
    let c = match (center, radius) {
        (Some(c), _) => [from[0] + c[0], from[1] + c[1]],
        (None, Some(r)) if r > 0.0 && from != to => {
            let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
            let l = dx.hypot(dy);
            let h = (r * r - l * l / 4.0).max(0.0).sqrt() * if clockwise { -1.0 } else { 1.0 };
            [from[0] + dx / 2.0 - dy / l * h, from[1] + dy / 2.0 + dx / l * h]
        }
        _ => return vec![to],
    };
    let start = (from[1] - c[1]).atan2(from[0] - c[0]);
    let end = (to[1] - c[1]).atan2(to[0] - c[0]);
    let mut sweep = if clockwise { -(start - end).rem_euclid(TAU) } else { (end - start).rem_euclid(TAU) };
    if from == to {
        sweep = if clockwise { -TAU } else { TAU };
    }
    shape::arc(from, to, c, sweep)
}
