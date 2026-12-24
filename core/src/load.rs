use crate::gerber;
use crate::excellon;
use crate::layer::Kind;
use crate::model::{Capsule, Error, Format, LoadOptions, Model, Result, Vertex};
use crate::notes::Notes;
use crate::shape::Stream;
use std::path::Path;
use std::time::Instant;

const MAX_FILE_SIZE: u64 = 300_000_000;
/// How much of a file is looked at to recognize it.
const LOOK: usize = 200_000;

pub fn load(path: &Path, options: &LoadOptions) -> Result<Model> {
    let say = |en: &str, tr: &str| Error::Message(options.lang.pick(en, tr));
    let failed = |e: std::io::Error| say(&format!("The file can't be opened: {e}"), &format!("Dosya açılamıyor: {e}"));
    let info = std::fs::metadata(path).map_err(failed)?;
    if !info.is_file() {
        return Err(say("This is not a file.", "Bu bir dosya değil."));
    }
    if info.len() > MAX_FILE_SIZE {
        return Err(say("The file is too large to preview.", "Dosya önizleme için çok büyük."));
    }
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    load_bytes(&std::fs::read(path).map_err(failed)?, &name, options)
}

/// What a file is, by its content alone.
pub fn recognize(data: &[u8]) -> Option<Format> {
    let look = &data[..data.len().min(LOOK)];
    if look.contains(&0) {
        return None;
    }
    let has = |text: &[u8]| look.windows(text.len()).any(|w| w == text);
    if has(b"%FS") || has(b"%MO") || has(b"%AD") || has(b"%AM") || has(b"%TF.") {
        return Some(Format::Gerber);
    }
    let text = String::from_utf8_lossy(look);
    let is_number = |t: &str| !t.is_empty() && t.bytes().all(|c| matches!(c, b'0'..=b'9' | b'+' | b'-' | b'.'));
    // Commands such as X100Y200D01
    let plots = text.split('*').take(5000).map(str::trim).filter(|c| {
        let c = c.trim_start_matches("G01").trim_start_matches("G54");
        c.starts_with(['X', 'Y']) && c.rsplit_once('D').is_some_and(|(_, d)| matches!(d, "1" | "2" | "3" | "01" | "02" | "03"))
    });
    if plots.count() > 0 {
        return Some(Format::Gerber);
    }
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(';')).take(20_000).collect();
    let holes = lines
        .iter()
        .filter(|l| {
            l.starts_with(['X', 'Y']) && l[1..].split(['X', 'Y']).all(|t| is_number(t.split("G85").next().unwrap_or("")) || t.starts_with("G85"))
        })
        .count();
    if lines.iter().take(50).any(|l| *l == "M48") {
        return Some(Format::Excellon);
    }
    let tool = lines.iter().any(|l| l.strip_prefix('T').is_some_and(|t| t.starts_with(|c: char| c.is_ascii_digit()) && !t.contains(' ')));
    // A program for a mill also has tools, but it says how deep it cuts.
    let mill = lines.iter().any(|l| l.starts_with(['G', 'X', 'Y', 'Z', 'N']) && l.contains(['Z', 'E']));
    (tool && holes > 0 && !mill).then_some(Format::Excellon)
}

pub fn load_bytes(data: &[u8], name: &str, options: &LoadOptions) -> Result<Model> {
    let fail = |en: &str, tr: &str| Err(Error::Message(options.lang.pick(en, tr)));
    if (options.cancelled)() {
        return Err(Error::Cancelled);
    }
    if data.trim_ascii().is_empty() {
        return fail("The file is empty.", "Dosya boş.");
    }
    let start = Instant::now();
    let mut notes = Notes::new(options.lang);
    let mut model = match recognize(data) {
        Some(Format::Gerber) => {
            let layer = gerber::read(data, options, start, &mut notes)?;
            let from_name = Kind::from_name(name);
            let kind = layer.function.or(from_name).unwrap_or_default();
            // For the outline, the middle of the line is the edge of the board.
            let mut model = place(layer.stream, kind != Kind::Outline);
            model.kind_guessed = layer.function.is_none() && from_name.is_some();
            Model { kind, metric: layer.metric, flashes: layer.flashes, strokes: layer.strokes, regions: layer.regions, ..model }
        }
        Some(Format::Excellon) => {
            let drill = excellon::read(data, options, start, &mut notes)?;
            let from_name = Kind::drill_from_name(name);
            let kind = drill.function.or(from_name).unwrap_or(Kind::Drill);
            let mut model = place(drill.stream, true);
            model.kind_guessed = drill.function.is_none() && from_name.is_some();
            Model { format: Format::Excellon, kind, metric: drill.metric, tools: drill.tools, ..model }
        }
        None => return fail("This is not a Gerber or Excellon file, or it is damaged.", "Bu bir Gerber ya da Excellon dosyası değil ya da dosya bozuk."),
    };
    if model.capsules.is_empty() && model.indices.is_empty() {
        let empty = match model.format {
            Format::Gerber => options.lang.pick("This layer is empty.", "Bu katman boş."),
            Format::Excellon => options.lang.pick("This drill file has no holes.", "Bu delik dosyasında delik yok."),
        };
        let note = notes.text();
        return Err(Error::Message(if note.is_empty() { empty } else { format!("{empty} {note}") }));
    }
    model.note = notes.text();
    Ok(model)
}

fn place(stream: Stream, width: bool) -> Model {
    let bounds = stream.bounds(width, false).or_else(|| stream.bounds(true, true)).unwrap_or_default();
    let [low, high] = bounds;
    let center = [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0];
    let local = |p: [f64; 2]| [(p[0] - center[0]) as f32, (p[1] - center[1]) as f32];
    Model {
        center,
        size: [high[0] - low[0], high[1] - low[1]],
        order_count: stream.orders.len(),
        capsules: stream
            .strokes
            .iter()
            .map(|s| Capsule { a: local(s.a), b: local(s.b), radius: s.radius as f32, inner: s.inner as f32, tag: s.tag })
            .collect(),
        vertices: stream.points.iter().map(|&(p, tag)| Vertex { position: local(p), tag }).collect(),
        indices: stream.indices,
        ..Model::default()
    }
}

