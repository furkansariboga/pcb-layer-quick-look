//! The border to C: the interface in `include/pcb_core.h`. All `unsafe` code of the crate is here.
//!
//! Every function trusts its caller to follow the header: pointers are either
//! null or valid, and handles are not used after they were freed.

use crate::camera::Camera;
use crate::layer::BACKGROUND;
use crate::model::{Capsule, Error, Format, Lang, LoadOptions, Model, Vertex};
use crate::{load, raster};
use std::ffi::{c_char, c_int, c_void, CStr, CString, OsStr};
use std::os::unix::ffi::OsStrExt;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::time::Duration;

/// Runs `f`. A panic must not unwind into C.
fn guard<T>(fallback: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(fallback)
}

type Cancelled = Option<extern "C" fn(*mut c_void) -> bool>;

/// `PLQModel`
pub struct ModelHandle {
    model: Model,
    kind: CString,
    note: CString,
}

#[repr(C)]
pub struct ModelView {
    capsules: *const Capsule,
    capsule_count: usize,
    vertices: *const Vertex,
    vertex_count: usize,
    indices: *const u32,
    index_count: usize,
    order_count: usize,
    center: [f64; 2],
    size: [f64; 2],
    kind: *const c_char,
    note: *const c_char,
    flashes: usize,
    strokes: usize,
    regions: usize,
    tool_count: usize,
    is_drill: bool,
    is_metric: bool,
    kind_guessed: bool,
}

#[repr(C)]
pub struct ToolView {
    diameter: f64,
    holes: usize,
    slots: usize,
    number: u32,
    color: u32,
}

#[no_mangle]
pub unsafe extern "C" fn plq_model_load(
    path: *const c_char,
    turkish: bool,
    max_seconds: f64,
    max_pieces: usize,
    cancelled: Cancelled,
    context: *mut c_void,
    out: *mut *mut ModelHandle,
    error: *mut c_char,
    error_size: usize,
) -> c_int {
    // SAFETY: the caller passes a C string and a place for the result.
    let path = Path::new(OsStr::from_bytes(unsafe { CStr::from_ptr(path) }.to_bytes()));
    unsafe { *out = std::ptr::null_mut() };
    let is_cancelled = || cancelled.is_some_and(|f| f(context));
    let lang = if turkish { Lang::Turkish } else { Lang::English };
    let max_time = Duration::try_from_secs_f64(max_seconds).unwrap_or(LoadOptions::default().max_time);
    let options = LoadOptions { cancelled: &is_cancelled, max_time, max_pieces, lang };
    let damaged = Error::Message(lang.pick("The file is damaged.", "Dosya bozuk."));
    match guard(Err(damaged), || load(path, &options)) {
        Ok(model) => {
            let text = |t: &str| CString::new(t).unwrap_or_default();
            let (kind, note) = (text(&model.kind.label(lang)), text(&model.note));
            unsafe { *out = Box::into_raw(Box::new(ModelHandle { model, kind, note })) };
            0
        }
        Err(e) => {
            if !error.is_null() && error_size > 0 {
                let message = e.to_string();
                let mut n = message.len().min(error_size - 1);
                while !message.is_char_boundary(n) {
                    n -= 1;
                }
                // SAFETY: n + 1 <= error_size.
                unsafe {
                    std::ptr::copy_nonoverlapping(message.as_ptr().cast(), error, n);
                    *error.add(n) = 0;
                }
            }
            if e == Error::Cancelled {
                2
            } else {
                1
            }
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn plq_model_view(model: *const ModelHandle, view: *mut ModelView) {
    let handle = unsafe { &*model };
    let m = &handle.model;
    let result = ModelView {
        capsules: m.capsules.as_ptr(),
        capsule_count: m.capsules.len(),
        vertices: m.vertices.as_ptr(),
        vertex_count: m.vertices.len(),
        indices: m.indices.as_ptr(),
        index_count: m.indices.len(),
        order_count: m.order_count,
        center: m.center,
        size: m.size,
        kind: handle.kind.as_ptr(),
        note: handle.note.as_ptr(),
        flashes: m.flashes,
        strokes: m.strokes,
        regions: m.regions,
        tool_count: m.tools.len(),
        is_drill: m.format == Format::Excellon,
        is_metric: m.metric,
        kind_guessed: m.kind_guessed,
    };
    unsafe { view.write(result) };
}

#[no_mangle]
pub unsafe extern "C" fn plq_model_tool(model: *const ModelHandle, index: usize, tool: *mut ToolView) -> bool {
    let tools = unsafe { &(*model).model.tools };
    let Some(t) = tools.get(index) else { return false };
    unsafe { tool.write(ToolView { diameter: t.diameter, holes: t.holes, slots: t.slots, number: t.number, color: t.color }) };
    true
}

/// Fills 256 * 4 bytes with RGBA. The last color is the background.
#[no_mangle]
pub unsafe extern "C" fn plq_model_palette(model: *const ModelHandle, dark: bool, rgba: *mut u8) {
    let model = unsafe { &(*model).model };
    let out = unsafe { std::slice::from_raw_parts_mut(rgba, 256 * 4) };
    let palette = model.kind.palette(dark);
    for (i, o) in out.chunks_exact_mut(4).enumerate() {
        let [r, g, b] = palette.get(i).copied().unwrap_or(BACKGROUND[usize::from(dark)]);
        o.copy_from_slice(&[r, g, b, 255]);
    }
}

#[no_mangle]
pub unsafe extern "C" fn plq_model_free(model: *mut ModelHandle) {
    if !model.is_null() {
        drop(unsafe { Box::from_raw(model) });
    }
}

#[no_mangle]
pub unsafe extern "C" fn plq_model_thumbnail(model: *const ModelHandle, width: u32, height: u32, pixels: *mut u8, size: usize) -> bool {
    let model = unsafe { &(*model).model };
    let out = unsafe { std::slice::from_raw_parts_mut(pixels, size) };
    guard(false, || {
        let image = raster::render(model, width, height, false);
        if image.len() != out.len() {
            return false;
        }
        out.copy_from_slice(&image);
        true
    })
}

#[no_mangle]
pub extern "C" fn plq_camera_new() -> *mut Camera {
    Box::into_raw(Box::default())
}
#[no_mangle]
pub unsafe extern "C" fn plq_camera_free(camera: *mut Camera) {
    if !camera.is_null() {
        drop(unsafe { Box::from_raw(camera) });
    }
}
#[no_mangle]
pub unsafe extern "C" fn plq_camera_set_model(camera: *mut Camera, model: *const ModelHandle) {
    let (c, m) = unsafe { (&mut *camera, &(*model).model) };
    c.set_size(m.size);
}
#[no_mangle]
pub unsafe extern "C" fn plq_camera_set_viewport(camera: *mut Camera, width: f64, height: f64, left: f64, top: f64, bottom: f64) {
    unsafe { &mut *camera }.set_viewport(width, height, [left, top, bottom]);
}
#[no_mangle]
pub unsafe extern "C" fn plq_camera_fit(camera: *mut Camera) {
    unsafe { &mut *camera }.fit();
}
#[no_mangle]
pub unsafe extern "C" fn plq_camera_pan(camera: *mut Camera, dx: f64, dy: f64) {
    unsafe { &mut *camera }.pan(dx, dy);
}
#[no_mangle]
pub unsafe extern "C" fn plq_camera_zoom(camera: *mut Camera, factor: f64, x: f64, y: f64) {
    unsafe { &mut *camera }.zoom(factor, x, y);
}

#[repr(C)]
pub struct CameraState {
    target: [f64; 2],
    points_per_mm: f64,
    magnification: f64,
}
#[no_mangle]
pub unsafe extern "C" fn plq_camera_state(camera: *const Camera, state: *mut CameraState) {
    let c = unsafe { &*camera };
    unsafe { state.write(CameraState { target: c.target(), points_per_mm: c.points_per_mm(), magnification: c.magnification() }) };
}
