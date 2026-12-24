//! Draws files without a graphics card: render <light|dark> <width> <height> <file> ...
//! writes a .ppm picture next to each file, for tests and comparisons. With
//! WINDOW=<pixels per mm>,<x>,<y> in the environment, the picture is black and
//! white, and its center shows that place.
#![allow(unknown_lints, clippy::chunks_exact_to_as_chunks)]
use pcb_core::{load, raster, LoadOptions};

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [look, width, height, files @ ..] = &arguments[..] else { panic!("render <light|dark> <width> <height> <file> ...") };
    let (width, height): (u32, u32) = (width.parse().expect("width"), height.parse().expect("height"));
    for file in files {
        let start = std::time::Instant::now();
        match load(file.as_ref(), &LoadOptions::default()) {
            Ok(m) => {
                let loaded = start.elapsed();
                let window: Option<Vec<f64>> = std::env::var("WINDOW").ok().map(|w| w.split(',').map(|v| v.parse().expect("number")).collect());
                let pixels = match window {
                    Some(w) => raster::paint(
                        &m,
                        width as usize,
                        height as usize,
                        raster::Window { scale: w[0], middle: [w[1] - m.center[0], w[2] - m.center[1]] },
                    )
                    .iter()
                    .flat_map(|&s| [if s > 0 { 255 } else { 0 }; 4])
                    .collect(),
                    None => raster::render(&m, width, height, look == "dark"),
                };
                println!(
                    "{file}: {:?}, {:.3} x {:.3} mm around {:.3} {:.3}, {} lines, {} triangles, {} orders, {loaded:.1?} + {:.1?} {}",
                    m.kind, m.size[0], m.size[1], m.center[0], m.center[1], m.capsules.len(), m.indices.len() / 3, m.order_count,
                    start.elapsed() - loaded, m.note
                );
                let mut ppm = format!("P6 {width} {height} 255\n").into_bytes();
                ppm.extend(pixels.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]));
                std::fs::write(format!("{file}.ppm"), ppm).expect("write");
            }
            Err(e) => println!("{file}: {e}"),
        }
    }
}
