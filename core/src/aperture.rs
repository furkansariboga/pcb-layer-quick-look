//! Apertures, and the macros that define their shape.

use crate::clock::Clock;
use crate::shape::{self, combine, outward, rectangle, rotated, Contour, Point, Stream, Transform};

#[derive(Clone, Debug, Default)]
pub struct Aperture {
    /// What a flash paints.
    pub stream: Stream,
    /// Set for a circle: the diameter of the lines it draws.
    pub circle: Option<f64>,
    /// Corners around it, to draw lines with other shapes.
    pub hull: Contour,
    pub is_block: bool,
}
impl Aperture {
    fn from_stream(mut stream: Stream) -> Self {
        let mut points: Vec<Point> = stream.points.iter().map(|p| p.0).collect();
        for s in &stream.strokes {
            for center in [s.a, s.b] {
                points.extend(shape::regular_polygon(center, s.radius * 2.0, 64));
            }
        }
        let hull = shape::hull(points);
        if !stream.points.is_empty() && hull.len() > 2 {
            let [low, high] = bounds(&hull);
            let (w, h) = (high[0] - low[0], high[1] - low[1]);
            let (x, y) = ((low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0);
            let (a, b) = if w > h { ([low[0], y], [high[0], y]) } else { ([x, low[1]], [x, high[1]]) };
            stream.hairline(a, b, w.min(h));
        }
        Aperture { hull, stream, circle: None, is_block: false }
    }
    pub fn block(stream: Stream) -> Self {
        Aperture { stream, is_block: true, ..Default::default() }
    }
    pub fn round(diameter: f64, hole: f64) -> Self {
        let mut stream = Stream::default();
        if diameter > 0.0 && hole < diameter {
            stream.ring([0.0; 2], diameter / 2.0, hole.max(0.0) / 2.0, true);
        }
        Aperture { stream, circle: Some(diameter), ..Default::default() }
    }
    /// The templates C, R, O and P. Sizes are in units of `unit` millimeters.
    pub fn standard(template: u8, values: &[f64], unit: f64) -> Option<Self> {
        let length = |i: usize| values.get(i).copied().unwrap_or(0.0).abs() * unit;
        // A second value for the hole made it a rectangle in old files.
        let hole = |i: usize| -> Option<Contour> {
            let (w, h) = (length(i), length(i + 1));
            (w > 0.0).then(|| if h > 0.0 { rectangle([0.0; 2], w, h) } else { shape::circle([0.0; 2], w / 2.0) })
        };
        let mut stream = Stream::default();
        let mut solid = |outline: Contour, hole: Option<Contour>| match hole {
            None => stream.convex(&outline, true),
            Some(h) => {
                stream.area(&combine(&[outline], &[h], true).unwrap_or_default(), true);
            }
        };
        let (w, h) = (length(0), length(1));
        match template {
            b'C' => {
                if values.len() < 3 {
                    return (!values.is_empty()).then(|| Self::round(w, length(1)));
                }
                solid(shape::circle([0.0; 2], w / 2.0), hole(1));
                return Some(Aperture { stream, circle: Some(w), ..Default::default() });
            }
            b'R' => solid(rectangle([0.0; 2], w, h), hole(2)),
            b'O' => {
                let r = w.min(h) / 2.0;
                let end = [w / 2.0 - r, h / 2.0 - r];
                let start = end.map(|c| -c);
                match hole(2) {
                    None => stream.stroke(start, end, r, true, 0),
                    hole => solid(shape::obround(start, end, r), hole),
                }
            }
            b'P' => {
                let n = *values.get(1)?;
                if !(3.0..=100.0).contains(&n) {
                    return None;
                }
                let turn = values.get(2).copied().unwrap_or(0.0);
                let corners = shape::regular_polygon([0.0; 2], w, n as usize);
                solid(corners.into_iter().map(|p| rotated(p, turn)).collect(), hole(3));
            }
            _ => return None,
        }
        (values.len() > 1).then(|| Self::from_stream(stream))
    }
    /// The width of the lines it draws, or None when they are not around its center.
    pub fn width(&self) -> Option<f64> {
        let [low, high] = bounds(&self.hull);
        (low[0] <= 0.0 && low[1] <= 0.0 && high[0] >= 0.0 && high[1] >= 0.0).then(|| (high[0] - low[0]).min(high[1] - low[1]))
    }
    /// The area that the aperture covers on its way from a to b.
    pub fn sweep(&self, a: Point, b: Point, t: &Transform) -> Contour {
        let corners = self.hull.iter().map(|&p| t.apply(p));
        shape::hull(corners.flat_map(|p| [[p[0] + a[0], p[1] + a[1]], [p[0] + b[0], p[1] + b[1]]]).collect())
    }
}

fn bounds(points: &[Point]) -> [Point; 2] {
    points.iter().fold([[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]], |[low, high], p| {
        [[low[0].min(p[0]), low[1].min(p[1])], [high[0].max(p[0]), high[1].max(p[1])]]
    })
}

#[derive(Clone, Debug, Default)]
pub struct Macro {
    body: Vec<String>,
}

enum Part {
    Stroke(Point, Point, f64, f64),
    Convex(Contour),
    Area(Vec<Contour>),
}
impl Part {
    fn contours(self) -> Vec<Contour> {
        match self {
            Part::Stroke(a, b, r, inner) if inner > 0.0 => {
                combine(&[shape::obround(a, b, r)], &[shape::circle(a, inner)], true).unwrap_or_default()
            }
            Part::Stroke(a, b, r, _) => vec![shape::obround(a, b, r)],
            Part::Convex(c) => vec![outward(c)],
            Part::Area(c) => c,
        }
    }
    fn paint(self, stream: &mut Stream) {
        match self {
            Part::Stroke(a, _, r, inner) if inner > 0.0 => stream.ring(a, r, inner, true),
            Part::Stroke(a, b, r, _) => stream.stroke(a, b, r, true, 0),
            Part::Convex(c) => stream.convex(&c, true),
            Part::Area(c) => {
                stream.area(&c, true);
            }
        }
    }
}

impl Macro {
    pub fn new(body: Vec<String>) -> Self {
        Macro { body }
    }

    /// Returns the aperture, and whether all of the macro was understood.
    pub fn build(&self, parameters: &[f64], unit: f64, clock: &Clock) -> (Aperture, bool) {
        let mut variables: Vec<f64> = parameters.to_vec();
        let mut parts: Vec<(bool, Part)> = vec![];
        let mut ok = true;
        for (i, text) in self.body.iter().enumerate() {
            if i % 256 == 255 && clock.stop() {
                ok = false;
                break;
            }
            let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
            if text.is_empty() || text.starts_with('0') {
                continue; // a comment
            }
            if let Some((name, value)) = text.strip_prefix('$').and_then(|t| t.split_once('=')) {
                match (name.parse::<usize>(), evaluate(value, &variables)) {
                    (Ok(n @ 1..=10_000), Some(v)) => {
                        if variables.len() < n {
                            variables.resize(n, 0.0);
                        }
                        variables[n - 1] = v;
                    }
                    _ => ok = false,
                }
                continue;
            }
            let mut words = text.split(',');
            let code = words.next().unwrap_or("");
            let values: Option<Vec<f64>> = words.map(|w| evaluate(w, &variables).filter(|v| v.is_finite())).collect();
            match values.and_then(|v| primitive(code, &v, unit)) {
                Some((dark, new)) => parts.extend(new.into_iter().map(|p| (dark, p))),
                None => ok = false,
            }
        }
        let mut stream = Stream::default();
        if parts.iter().all(|p| p.0) {
            for (_, part) in parts {
                part.paint(&mut stream);
            }
        } else {
            // Exposure off cuts holes into this aperture, not into what is below it.
            let mut whole: Vec<Contour> = vec![];
            let mut parts = parts.into_iter().peekable();
            while let Some((dark, first)) = parts.next() {
                let mut group = first.contours();
                while let Some((_, next)) = parts.next_if(|p| p.0 == dark) {
                    group.extend(next.contours());
                }
                if clock.stop() {
                    ok = false;
                    break;
                }
                match combine(&whole, &group, !dark) {
                    Some(result) => whole = result,
                    None => ok = false,
                }
            }
            ok &= stream.area(&whole, true);
        }
        (Aperture::from_stream(stream), ok)
    }
}

/// Exposure and shapes, in millimeters.
fn primitive(code: &str, v: &[f64], unit: f64) -> Option<(bool, Vec<Part>)> {
    let need = |n: usize| (v.len() >= n).then_some(());
    let mm = |i: usize| v[i] * unit;
    let turn = |i: usize| v.get(i).copied().unwrap_or(0.0);
    let turned = |c: Contour, degrees: f64| -> Contour { c.into_iter().map(|p| rotated(p, degrees)).collect() };
    let on = v.first().is_some_and(|&e| e != 0.0);
    Some(match code {
        "1" => {
            need(4)?;
            let center = rotated([mm(2), mm(3)], turn(4));
            (on, if v[1] > 0.0 { vec![Part::Stroke(center, center, mm(1) / 2.0, 0.0)] } else { vec![] })
        }
        "2" | "20" => {
            need(6)?;
            let (a, b, w) = ([mm(2), mm(3)], [mm(4), mm(5)], mm(1) / 2.0);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l = dx.hypot(dy);
            if l == 0.0 {
                return Some((on, vec![]));
            }
            let s = [-dy / l * w, dx / l * w];
            let c = vec![[a[0] - s[0], a[1] - s[1]], [b[0] - s[0], b[1] - s[1]], [b[0] + s[0], b[1] + s[1]], [a[0] + s[0], a[1] + s[1]]];
            (on, vec![Part::Convex(turned(c, turn(6)))])
        }
        "21" => {
            need(5)?;
            (on, vec![Part::Convex(turned(rectangle([mm(3), mm(4)], mm(1), mm(2)), turn(5)))])
        }
        "22" => {
            need(5)?;
            let center = [mm(3) + mm(1) / 2.0, mm(4) + mm(2) / 2.0];
            (on, vec![Part::Convex(turned(rectangle(center, mm(1), mm(2)), turn(5)))])
        }
        "4" => {
            need(2)?;
            if !(2.0..=100_000.0).contains(&v[1]) {
                return None;
            }
            let n = v[1] as usize + 1; // the start is there twice
            need(2 + n * 2)?;
            let c = (0..n).map(|i| [mm(2 + i * 2), mm(3 + i * 2)]).collect();
            (on, vec![Part::Area(vec![outward(turned(c, turn(2 + n * 2)))])])
        }
        "5" => {
            need(5)?;
            if !(3.0..=100.0).contains(&v[1]) {
                return None;
            }
            (on, vec![Part::Convex(turned(shape::regular_polygon([mm(2), mm(3)], mm(4), v[1] as usize), turn(5)))])
        }
        "6" => {
            need(8)?;
            let center = rotated([mm(0), mm(1)], turn(8));
            let mut parts = vec![];
            let mut diameter = mm(2);
            for _ in 0..(v[5].clamp(0.0, 1000.0) as usize) {
                if !(diameter > 0.0) {
                    break;
                }
                parts.push(Part::Stroke(center, center, diameter / 2.0, (diameter / 2.0 - mm(3)).max(0.0)));
                let next = diameter - 2.0 * (mm(3) + mm(4));
                if !(next < diameter) {
                    break;
                }
                diameter = next;
            }
            for (w, h) in [(mm(7), mm(6)), (mm(6), mm(7))] {
                if w > 0.0 && h > 0.0 {
                    parts.push(Part::Convex(turned(rectangle([mm(0), mm(1)], w, h), turn(8))));
                }
            }
            (true, parts)
        }
        "7" => {
            need(5)?;
            let (center, outer, inner, gap) = ([mm(0), mm(1)], mm(2), mm(3).max(0.0), mm(4));
            if !(outer > inner) {
                return Some((true, vec![]));
            }
            let mut cut = vec![];
            if inner > 0.0 {
                cut.push(shape::circle(center, inner / 2.0));
            }
            if gap > 0.0 {
                cut.push(rectangle(center, gap, outer * 1.1));
                cut.push(rectangle(center, outer * 1.1, gap));
            }
            let c = combine(&[shape::circle(center, outer / 2.0)], &cut, true)?;
            (true, vec![Part::Area(c.into_iter().map(|c| turned(c, turn(5))).collect())])
        }
        _ => return None,
    })
}

/// Arithmetic of macros: numbers, $n, + - x /, and brackets.
pub fn evaluate(text: &str, variables: &[f64]) -> Option<f64> {
    let mut p = Expression { text: text.as_bytes(), at: 0, variables, depth: 0 };
    let value = p.sum()?;
    (p.at == p.text.len()).then_some(value)
}
struct Expression<'a> {
    text: &'a [u8],
    at: usize,
    variables: &'a [f64],
    depth: usize,
}
impl Expression<'_> {
    fn next_if(&mut self, wanted: &[u8]) -> Option<u8> {
        let c = *self.text.get(self.at).filter(|c| wanted.contains(c))?;
        self.at += 1;
        Some(c)
    }
    fn sum(&mut self) -> Option<f64> {
        let mut value = self.product()?;
        while let Some(c) = self.next_if(b"+-") {
            let other = self.product()?;
            value = if c == b'+' { value + other } else { value - other };
        }
        Some(value)
    }
    fn product(&mut self) -> Option<f64> {
        let mut value = self.factor()?;
        while let Some(c) = self.next_if(b"xX/") {
            let other = self.factor()?;
            value = if c == b'/' { value / other } else { value * other };
        }
        Some(value)
    }
    fn factor(&mut self) -> Option<f64> {
        let mut sign = 1.0;
        while let Some(c) = self.next_if(b"+-") {
            if c == b'-' {
                sign = -sign;
            }
        }
        if self.next_if(b"(").is_some() {
            self.depth += 1;
            if self.depth > 100 {
                return None;
            }
            let value = self.sum()?;
            self.next_if(b")")?;
            self.depth -= 1;
            return Some(sign * value);
        }
        let variable = self.next_if(b"$").is_some();
        let start = self.at;
        while self.next_if(b"0123456789.").is_some() {}
        let number = std::str::from_utf8(&self.text[start..self.at]).ok()?;
        if variable {
            // One that was never set is 0.
            let n: usize = number.parse().ok()?;
            return Some(sign * n.checked_sub(1).and_then(|i| self.variables.get(i)).copied().unwrap_or(0.0));
        }
        number.parse::<f64>().ok().map(|v| sign * v)
    }
}
