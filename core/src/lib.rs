//! The part of PCB Layer Quick Look that reads untrusted files and does the math.
//! `unsafe` is allowed only in `ffi`, at the border to C.
#![deny(unsafe_code)]
#![allow(clippy::needless_range_loop, clippy::neg_cmp_op_on_partial_ord)] // math, and NaN
#![allow(unknown_lints, clippy::chunks_exact_to_as_chunks)] // too new for older compilers

mod aperture;
pub mod camera;
mod clock;
mod excellon;
#[allow(unsafe_code)]
mod ffi;
mod gerber;
pub mod layer;
mod load;
mod model;
mod notes;
pub mod raster;
mod shape;

pub use load::{load, load_bytes, recognize};
pub use model::{Capsule, Error, Format, Lang, LoadOptions, Model, Result, Tool, Vertex, CLEAR};
