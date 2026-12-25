//! Draws a layer without a graphics card, for thumbnails and tests.

use crate::layer::BACKGROUND;
use crate::model::{Capsule, Model, CLEAR};
use std::time::{Duration, Instant};

/// Then the picture stays as it is.
const MAX_TIME: Duration = Duration::from_secs(6);
/// How many samples and rows are painted between two looks at the clock.
const LOOK_AFTER: usize = 5_000_000;

/// Samples per pixel, in each direction.
const FINE: usize = 4;
const MAX_SIDE: u32 = 4096;
const MARGIN: f64 = 0.06;

/// Where the picture shows the model: pixels per millimeter, and what is in its
/// center, relative to the center of the model.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub scale: f64,
    pub middle: [f64; 2],
}
impl Window {
    pub fn fit(model: &Model, width: u32, height: u32) -> Self {
        let (w, h) = (f64::from(width) * (1.0 - 2.0 * MARGIN), f64::from(height) * (1.0 - 2.0 * MARGIN));
        let scale = (w / model.size[0].max(1e-6)).min(h / model.size[1].max(1e-6));
        Window { scale: scale.min(1e6), middle: [0.0; 2] }
    }
}

/// RGBA, top row first.
pub fn render(model: &Model, width: u32, height: u32, dark: bool) -> Vec<u8> {
    let window = Window::fit(model, width, height);
    let (w, h) = (width.min(MAX_SIDE) as usize, height.min(MAX_SIDE) as usize);
    let samples = paint(model, w * FINE, h * FINE, Window { scale: window.scale * FINE as f64, ..window });
    let background = BACKGROUND[usize::from(dark)];
    let mut colors = [background; 256];
    for (i, c) in model.kind.palette(dark).into_iter().enumerate() {
        colors[i + 1] = c;
    }
    let mut pixels = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 3];
            for row in 0..FINE {
                let start = (y * FINE + row) * w * FINE + x * FINE;
                for &s in &samples[start..start + FINE] {
                    let c = colors[s as usize];
                    for k in 0..3 {
                        sum[k] += u32::from(c[k]);
                    }
                }
            }
            let n = (FINE * FINE) as u32;
            pixels.extend(sum.map(|s| ((s + n / 2) / n) as u8));
            pixels.push(255);
        }
    }
    pixels
}

/// One byte for each sample: 0 for the background, or a palette index plus 1.
pub fn paint(model: &Model, width: usize, height: usize, window: Window) -> Vec<u8> {
    let mut canvas = Canvas { samples: vec![0; width * height], width, height, work: 0, end: Instant::now() + MAX_TIME, late: false };
    let s = window.scale;
    let place = |p: [f32; 2]| {
        [(f64::from(p[0]) - window.middle[0]) * s + width as f64 / 2.0, height as f64 / 2.0 - (f64::from(p[1]) - window.middle[1]) * s]
    };
    let value = |tag: u32| if tag & 255 == CLEAR { 0 } else { (tag & 255) as u8 + 1 };
    let mut capsules = model.capsules.iter().peekable();
    let mut triangles = model.indices.chunks_exact(3).peekable();
    let order_of = |t: &[u32]| model.vertices.get(t[0] as usize).map_or(0, |v| v.tag >> 8);
    while !canvas.late {
        let (a, b) = (capsules.peek().map(|c| c.tag >> 8), triangles.peek().map(|t| order_of(t)));
        let order = match (a, b) {
            (None, None) => break,
            (a, b) => a.unwrap_or(u32::MAX).min(b.unwrap_or(u32::MAX)),
        };
        while let Some(c) = capsules.next_if(|c| !canvas.late && c.tag >> 8 <= order) {
            canvas.capsule(place(c.a), place(c.b), c, s, value(c.tag));
        }
        while let Some(t) = triangles.next_if(|t| !canvas.late && order_of(t) <= order) {
            let corners = [0, 1, 2].map(|i| model.vertices.get(t[i] as usize));
            if let [Some(a), Some(b), Some(c)] = corners {
                canvas.triangle([place(a.position), place(b.position), place(c.position)], value(a.tag));
            }
        }
    }
    canvas.samples
}

struct Canvas {
    samples: Vec<u8>,
    width: usize,
    height: usize,
    /// Since the last look at the clock.
    work: usize,
    end: Instant,
    late: bool,
}
impl Canvas {
    fn count(&mut self, work: usize) {
        self.work += work;
        if self.work > LOOK_AFTER {
            self.work = 0;
            self.late = Instant::now() > self.end;
        }
    }
    /// Rows whose middle is between two heights.
    fn rows(&self, low: f64, high: f64) -> std::ops::Range<usize> {
        let clamp = |v: f64| (v - 0.5).ceil().clamp(0.0, self.height as f64) as usize;
        clamp(low)..clamp(high)
    }
    fn span(&mut self, y: usize, from: f64, to: f64, value: u8) {
        let clamp = |v: f64| (v - 0.5).ceil().clamp(0.0, self.width as f64) as usize;
        let (a, b) = (clamp(from), clamp(to));
        self.count(b.saturating_sub(a) + 10);
        if a < b {
            self.samples[y * self.width + a..y * self.width + b].fill(value);
        }
    }
    fn capsule(&mut self, a: [f64; 2], b: [f64; 2], c: &Capsule, scale: f64, value: u8) {
        let mut r = f64::from(c.radius) * scale;
        let mut inner = f64::from(c.inner) * scale;
        if c.radius == 0.0 && c.inner > 0.0 {
            // A hairline: only for what is thinner than this
            if inner >= 1.5 {
                return;
            }
            inner = 0.0;
        }
        if value != 0 {
            r = r.max(0.75); // stays visible
        }
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = dx.hypot(dy);
        let n = if l > 0.0 { [-dy / l * r, dx / l * r] } else { [0.0; 2] };
        let corners = [[a[0] + n[0], a[1] + n[1]], [b[0] + n[0], b[1] + n[1]], [b[0] - n[0], b[1] - n[1]], [a[0] - n[0], a[1] - n[1]]];
        for y in self.rows(a[1].min(b[1]) - r, a[1].max(b[1]) + r) {
            let middle = y as f64 + 0.5;
            let mut span = (f64::INFINITY, f64::NEG_INFINITY);
            for p in [a, b] {
                let d = middle - p[1];
                if d.abs() < r {
                    let half = (r * r - d * d).sqrt();
                    span = (span.0.min(p[0] - half), span.1.max(p[0] + half));
                }
            }
            if l > 0.0 {
                crossings(&corners, middle, &mut span);
            }
            if inner > 0.0 && (middle - a[1]).abs() < inner {
                let half = (inner * inner - (middle - a[1]).powi(2)).sqrt();
                self.span(y, span.0, a[0] - half, value);
                self.span(y, a[0] + half, span.1, value);
            } else {
                self.span(y, span.0, span.1, value);
            }
        }
    }
    fn triangle(&mut self, corners: [[f64; 2]; 3], value: u8) {
        let ys = corners.map(|c| c[1]);
        for y in self.rows(ys[0].min(ys[1]).min(ys[2]), ys[0].max(ys[1]).max(ys[2])) {
            let mut span = (f64::INFINITY, f64::NEG_INFINITY);
            crossings(&corners, y as f64 + 0.5, &mut span);
            self.span(y, span.0, span.1, value);
        }
    }
}

/// Widens a span to where a row crosses the sides of a convex polygon.
fn crossings(corners: &[[f64; 2]], y: f64, span: &mut (f64, f64)) {
    for i in 0..corners.len() {
        let (p, q) = (corners[i], corners[(i + 1) % corners.len()]);
        if (p[1] <= y) != (q[1] <= y) {
            let x = p[0] + (y - p[1]) / (q[1] - p[1]) * (q[0] - p[0]);
            *span = (span.0.min(x), span.1.max(x));
        }
    }
}
