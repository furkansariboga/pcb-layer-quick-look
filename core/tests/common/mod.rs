#![allow(dead_code)]
use pcb_core::raster::{paint, Window};
use pcb_core::{load_bytes, Error, LoadOptions, Model};

pub fn load(text: &str) -> Model {
    load_bytes(text.as_bytes(), "test.gbr", &LoadOptions::default()).unwrap_or_else(|e| panic!("{e}\n{text}"))
}
pub fn error(data: &[u8]) -> String {
    match load_bytes(data, "test.gbr", &LoadOptions::default()) {
        Err(Error::Message(text)) => text,
        Err(e) => panic!("{e}"),
        Ok(_) => panic!("this was read"),
    }
}
/// Millimeters, 3.6, circle D10 1 mm, rectangle D11 2 x 1 mm.
pub fn gerber(body: &str) -> String {
    format!("%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1*%\n%ADD11R,2X1*%\n{body}\nM02*\n")
}
pub fn mm(body: &str) -> Model {
    load(&gerber(body))
}
/// What is painted at a place in the coordinates of the file: a palette index, or None.
pub fn at(model: &Model, x: f64, y: f64) -> Option<u8> {
    let window = Window { scale: 1000.0, middle: [x - model.center[0], y - model.center[1]] };
    paint(model, 1, 1, window)[0].checked_sub(1)
}
pub fn dark(model: &Model, x: f64, y: f64) -> bool {
    at(model, x, y).is_some()
}
/// The painted area in square millimeters.
pub fn area(model: &Model) -> f64 {
    let side = model.size[0].max(model.size[1]) * 1.05;
    let n = 3000;
    let samples = paint(model, n, n, Window { scale: n as f64 / side, middle: [0.0; 2] });
    samples.iter().filter(|s| **s > 0).count() as f64 * (side / n as f64).powi(2)
}
#[track_caller]
pub fn near(value: f64, wanted: f64, tolerance: f64) {
    assert!((value - wanted).abs() <= tolerance, "{value} is not {wanted}");
}
#[track_caller]
pub fn size(model: &Model, w: f64, h: f64) {
    near(model.size[0], w, 0.002);
    near(model.size[1], h, 0.002);
}
