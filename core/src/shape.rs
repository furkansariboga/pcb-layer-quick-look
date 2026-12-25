//! Geometry: a list of painted things, and the areas they are made of.

use crate::clock::Clock;
use crate::model::CLEAR;
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use i_triangle::float::triangulatable::Triangulatable;
use std::f64::consts::{PI, TAU};
use std::panic::{catch_unwind, AssertUnwindSafe};

pub type Point = [f64; 2];
pub type Contour = Vec<Point>;

/// How far a polygon may be from the curve that it stands for, in millimeters.
pub const TOLERANCE: f64 = 2.5e-4;

/// First the matrix, then the offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub m: [[f64; 2]; 2],
    pub t: Point,
}
impl Default for Transform {
    fn default() -> Self {
        Transform { m: [[1.0, 0.0], [0.0, 1.0]], t: [0.0; 2] }
    }
}
impl Transform {
    pub fn offset(t: Point) -> Self {
        Transform { t, ..Self::default() }
    }
    /// Mirrors, then rotates counterclockwise, then scales.
    pub fn new(mirror_x: bool, mirror_y: bool, degrees: f64, scale: f64) -> Self {
        let (s, c) = sin_cos_degrees(degrees);
        let (x, y) = (if mirror_x { -scale } else { scale }, if mirror_y { -scale } else { scale });
        Transform { m: [[c * x, -s * y], [s * x, c * y]], t: [0.0; 2] }
    }
    pub fn apply(&self, p: Point) -> Point {
        [self.m[0][0] * p[0] + self.m[0][1] * p[1] + self.t[0], self.m[1][0] * p[0] + self.m[1][1] * p[1] + self.t[1]]
    }
    pub fn scale(&self) -> f64 {
        (self.m[0][0] * self.m[1][1] - self.m[0][1] * self.m[1][0]).abs().sqrt()
    }
}

/// Exact for right angles.
pub fn sin_cos_degrees(degrees: f64) -> (f64, f64) {
    match degrees.rem_euclid(360.0) {
        0.0 => (0.0, 1.0),
        90.0 => (1.0, 0.0),
        180.0 => (0.0, -1.0),
        270.0 => (-1.0, 0.0),
        d => d.to_radians().sin_cos(),
    }
}
pub fn rotated(p: Point, degrees: f64) -> Point {
    let (s, c) = sin_cos_degrees(degrees);
    [p[0] * c - p[1] * s, p[0] * s + p[1] * c]
}

#[derive(Clone, Copy, Debug)]
pub struct Stroke {
    pub a: Point,
    pub b: Point,
    pub radius: f64,
    pub inner: f64,
    pub tag: u32,
}

/// Painted things in order. Things of one polarity that follow each other have
/// the same order number.
#[derive(Clone, Debug, Default)]
pub struct Stream {
    pub strokes: Vec<Stroke>,
    pub points: Vec<(Point, u32)>,
    pub indices: Vec<u32>,
    /// For each order number, whether it is dark.
    pub orders: Vec<bool>,
}

/// Tags have 24 bits for the order.
const MAX_ORDERS: usize = 1 << 24;

impl Stream {
    pub fn len(&self) -> usize {
        self.strokes.len() + self.points.len() + self.indices.len() / 3
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn tag(&mut self, dark: bool, color: u32) -> u32 {
        if self.orders.last() != Some(&dark) && self.orders.len() < MAX_ORDERS {
            self.orders.push(dark);
        }
        (self.orders.len() as u32 - 1) << 8 | if dark { color } else { CLEAR }
    }
    pub fn stroke(&mut self, a: Point, b: Point, radius: f64, dark: bool, color: u32) {
        let tag = self.tag(dark, color);
        self.strokes.push(Stroke { a, b, radius, inner: 0.0, tag });
    }
    /// The middle of a dark thing of some width. It is painted only where that thing
    /// is thinner than a pixel, so that it does not break up or vanish.
    pub fn hairline(&mut self, a: Point, b: Point, width: f64) {
        let tag = self.tag(true, 0);
        self.strokes.push(Stroke { a, b, radius: 0.0, inner: width.max(1e-6), tag });
    }
    pub fn ring(&mut self, center: Point, radius: f64, inner: f64, dark: bool) {
        let tag = self.tag(dark, 0);
        self.strokes.push(Stroke { a: center, b: center, radius, inner, tag });
    }
    /// Corners in either direction.
    pub fn convex(&mut self, corners: &[Point], dark: bool) {
        if corners.len() < 3 {
            return;
        }
        let tag = self.tag(dark, 0);
        let first = self.points.len() as u32;
        self.points.extend(corners.iter().map(|&p| (p, tag)));
        for i in 1..corners.len() as u32 - 1 {
            self.indices.extend([first, first + i, first + i + 1]);
        }
    }
    /// The area with a winding number that is not 0. Returns false when that failed.
    pub fn area(&mut self, contours: &[Contour], dark: bool) -> bool {
        // Coordinates around 0 keep the precision, wherever the area is.
        let Some(&origin) = contours.iter().flatten().next() else { return true };
        let local: Vec<Contour> =
            contours.iter().filter(|c| c.len() > 2).map(|c| c.iter().map(|p| [p[0] - origin[0], p[1] - origin[1]]).collect()).collect();
        if local.is_empty() {
            return true;
        }
        let mesh = catch_unwind(AssertUnwindSafe(|| local.triangulate().to_triangulation::<u32>()));
        let Ok(mesh) = mesh else { return false };
        if mesh.indices.is_empty() {
            return true;
        }
        let tag = self.tag(dark, 0);
        let first = self.points.len() as u32;
        self.points.extend(mesh.points.iter().map(|p| ([p[0] + origin[0], p[1] + origin[1]], tag)));
        self.indices.extend(mesh.indices.iter().map(|i| i + first));
        true
    }
    /// Paints all of `other`. With `invert`, dark becomes clear and clear becomes dark.
    pub fn append(&mut self, other: &Stream, t: &Transform, invert: bool) {
        // An order only exists once something needs it, so this creates no empty ones.
        let tags: Vec<u32> = other.orders.iter().map(|&dark| self.tag(dark != invert, 0) & !255).collect();
        let scale = t.scale();
        let tag = |old: u32| {
            let order = (old >> 8) as usize;
            let color = if other.orders[order] == invert {
                CLEAR
            } else if old & 255 == CLEAR {
                0
            } else {
                old & 255
            };
            tags[order] | color
        };
        self.strokes.extend(other.strokes.iter().map(|s| Stroke {
            a: t.apply(s.a),
            b: t.apply(s.b),
            radius: s.radius * scale,
            inner: s.inner * scale,
            tag: tag(s.tag),
        }));
        let first = self.points.len() as u32;
        self.points.extend(other.points.iter().map(|&(p, old)| (t.apply(p), tag(old))));
        self.indices.extend(other.indices.iter().map(|i| i + first));
    }
    /// Lowest and highest coordinates of what is dark, or with `clear`, of everything.
    pub fn bounds(&self, width: bool, clear: bool) -> Option<[Point; 2]> {
        let mut b = [[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]];
        let mut add = |p: Point, r: f64| {
            for k in 0..2 {
                b[0][k] = b[0][k].min(p[k] - r);
                b[1][k] = b[1][k].max(p[k] + r);
            }
        };
        for s in self.strokes.iter().filter(|s| clear || s.tag & 255 != CLEAR) {
            let r = if width { s.radius } else { 0.0 };
            add(s.a, r);
            add(s.b, r);
        }
        for (p, _) in self.points.iter().filter(|p| clear || p.1 & 255 != CLEAR) {
            add(*p, 0.0);
        }
        (b[0][0] <= b[1][0] && b[0][1] <= b[1][1]).then_some(b)
    }
}

/// Below this mean width, an area gets hairlines along its edge.
const THIN: f64 = 0.5;

impl Stream {
    pub fn thin_edges(&mut self, contour: &[Point]) {
        let sides = || (0..contour.len()).map(|i| (contour[i], contour[(i + 1) % contour.len()]));
        let origin = contour.first().copied().unwrap_or_default();
        let area: f64 = sides().map(|(p, q)| (p[0] - origin[0]) * (q[1] - origin[1]) - (p[1] - origin[1]) * (q[0] - origin[0])).sum::<f64>() / 2.0;
        let around: f64 = sides().map(|(p, q)| (q[0] - p[0]).hypot(q[1] - p[1])).sum();
        let width = 2.0 * area.abs() / around;
        if width < THIN {
            for (p, q) in sides() {
                self.hairline(p, q, width);
            }
        }
    }
}

/// Sides that cross each other need time and memory for each crossing.
const MAX_CROSSINGS: usize = 1_000_000;

/// Whether an area has too many crossings, or there is no time to find out.
pub fn is_tangled(contour: &[Point], clock: &Clock) -> bool {
    if contour.len() < 1000 {
        return false; // cannot be that bad
    }
    let mut sides: Vec<[Point; 2]> = (0..contour.len()).map(|i| [contour[i], contour[(i + 1) % contour.len()]]).collect();
    // Along the axis where fewer sides are next to each other
    let extent = |k: usize| sides.iter().map(|s| (s[1][k] - s[0][k]).abs()).sum::<f64>();
    let range = |k: usize| {
        let (low, high) = contour.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |b, p| (b.0.min(p[k]), b.1.max(p[k])));
        (high - low).max(1e-9)
    };
    let k = usize::from(extent(1) / range(1) < extent(0) / range(0));
    for s in &mut sides {
        if s[0][k] > s[1][k] {
            s.swap(0, 1);
        }
    }
    sides.sort_by(|a, b| a[0][k].total_cmp(&b[0][k]));
    let turn = |a: Point, b: Point, c: Point| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let (mut crossings, mut looks) = (0, 0);
    for (i, s) in sides.iter().enumerate() {
        for t in sides[i + 1..].iter().take_while(|t| t[0][k] <= s[1][k]) {
            looks += 1;
            if looks % 4_000_000 == 0 && clock.stop() {
                return true;
            }
            if turn(s[0], s[1], t[0]) * turn(s[0], s[1], t[1]) < 0.0 && turn(t[0], t[1], s[0]) * turn(t[0], t[1], s[1]) < 0.0 {
                crossings += 1;
                if crossings > MAX_CROSSINGS {
                    return true;
                }
            }
        }
    }
    false
}

/// How many lines an arc needs.
fn arc_steps(radius: f64, sweep: f64) -> usize {
    if !(radius > TOLERANCE) {
        return 1;
    }
    let step = 2.0 * (1.0 - TOLERANCE / radius).acos();
    ((sweep.abs() / step).ceil() as usize).clamp(((sweep.abs() / (PI / 4.0)).ceil() as usize).max(1), 4000)
}

/// Points of an arc after its start. The end is exact. The radius changes evenly
/// when both ends are not at the same distance from the center.
pub fn arc(from: Point, to: Point, center: Point, sweep: f64) -> Vec<Point> {
    let (dx, dy) = (from[0] - center[0], from[1] - center[1]);
    let (r0, r1) = (dx.hypot(dy), (to[0] - center[0]).hypot(to[1] - center[1]));
    let start = dy.atan2(dx);
    let n = arc_steps(r0.max(r1), sweep);
    let mut points: Vec<Point> = (1..n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let (s, c) = (start + sweep * t).sin_cos();
            let r = r0 + (r1 - r0) * t;
            [center[0] + r * c, center[1] + r * s]
        })
        .collect();
    points.push(to);
    points
}

pub fn circle(center: Point, radius: f64) -> Contour {
    let from = [center[0] + radius, center[1]];
    arc(from, from, center, TAU)
}
pub fn rectangle(center: Point, w: f64, h: f64) -> Contour {
    let ([x, y], w, h) = (center, w / 2.0, h / 2.0);
    vec![[x - w, y - h], [x + w, y - h], [x + w, y + h], [x - w, y + h]]
}
pub fn regular_polygon(center: Point, diameter: f64, corners: usize) -> Contour {
    (0..corners)
        .map(|i| {
            let (s, c) = sin_cos_degrees(360.0 * i as f64 / corners as f64);
            [center[0] + c * diameter / 2.0, center[1] + s * diameter / 2.0]
        })
        .collect()
}
/// A line with round ends, as a polygon.
pub fn obround(a: Point, b: Point, radius: f64) -> Contour {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = dx.hypot(dy);
    let side = if l > 0.0 { [-dy / l * radius, dx / l * radius] } else { [0.0, radius] };
    let (a1, a2) = ([a[0] + side[0], a[1] + side[1]], [a[0] - side[0], a[1] - side[1]]);
    let (b1, b2) = ([b[0] - side[0], b[1] - side[1]], [b[0] + side[0], b[1] + side[1]]);
    let mut c = vec![a1];
    c.extend(arc(a1, a2, a, PI));
    c.push(b1);
    c.extend(arc(b1, b2, b, PI));
    c
}

/// Turns a contour counterclockwise, so that overlapping ones add up.
pub fn outward(mut c: Contour) -> Contour {
    let area: f64 = (0..c.len()).map(|i| (c[i], c[(i + 1) % c.len()])).map(|(p, q)| p[0] * q[1] - p[1] * q[0]).sum();
    if area < 0.0 {
        c.reverse();
    }
    c
}

/// Joins or cuts areas. Holes of the result run the other way around.
pub fn combine(a: &[Contour], b: &[Contour], cut: bool) -> Option<Vec<Contour>> {
    let rule = if cut { OverlayRule::Difference } else { OverlayRule::Union };
    catch_unwind(AssertUnwindSafe(|| a.to_vec().overlay(&b.to_vec(), rule, FillRule::NonZero))).ok().map(|shapes| shapes.into_iter().flatten().collect())
}

/// Counterclockwise.
pub fn hull(mut points: Vec<Point>) -> Contour {
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let half = |points: &mut dyn Iterator<Item = Point>| {
        let mut h: Contour = vec![];
        for p in points {
            while h.len() > 1 {
                let (a, b) = (h[h.len() - 2], h[h.len() - 1]);
                if (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) > 0.0 {
                    break;
                }
                h.pop();
            }
            h.push(p);
        }
        h.pop();
        h
    };
    let mut result = half(&mut points.iter().copied());
    result.extend(half(&mut points.iter().rev().copied()));
    result
}
