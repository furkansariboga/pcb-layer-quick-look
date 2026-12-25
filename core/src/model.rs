use crate::layer::Kind;
use std::time::Duration;

/// The language of the texts for the user.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    English,
    Turkish,
}
impl Lang {
    pub fn pick(self, english: &str, turkish: &str) -> String {
        if self == Lang::Turkish { turkish } else { english }.into()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Cancelled,
    Message(String),
}
pub type Result<T> = std::result::Result<T, Error>;

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Error::Cancelled => f.write_str("Cancelled."),
            Error::Message(text) => f.write_str(text),
        }
    }
}
impl std::error::Error for Error {}

pub struct LoadOptions<'a> {
    pub cancelled: &'a dyn Fn() -> bool,
    /// After this time, what is there so far is shown.
    pub max_time: Duration,
    /// Strokes, flashes, points and triangles, together.
    pub max_pieces: usize,
    pub lang: Lang,
}
impl Default for LoadOptions<'_> {
    fn default() -> Self {
        LoadOptions { cancelled: &|| false, max_time: Duration::from_secs(30), max_pieces: 4_000_000, lang: Lang::English }
    }
}

/// In the lower 8 bits of a tag: paint this with the background.
pub const CLEAR: u32 = 255;

/// A line with round ends. With `a == b` it is a disc, and `inner` its hole.
/// With `radius == 0` and `inner > 0` it is the middle of something that is `inner`
/// wide, to be painted only while that is thinner than a pixel.
/// Millimeters, relative to `Model::center`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Capsule {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub radius: f32,
    pub inner: f32,
    /// The order above the lower 8 bits: a higher one covers a lower one. The
    /// lower 8 bits are an index into the palette, or `CLEAR`.
    pub tag: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub position: [f32; 2],
    pub tag: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tool {
    pub number: u32,
    /// Millimeters. 0 when the file does not say it.
    pub diameter: f64,
    pub holes: usize,
    pub slots: usize,
    /// Index into the palette.
    pub color: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    #[default]
    Gerber,
    Excellon,
}

/// A layer, ready to be shown. Both lists are sorted by the order in their tags.
#[derive(Default)]
pub struct Model {
    pub format: Format,
    pub kind: Kind,
    /// The kind comes from the name of the file, not from its content.
    pub kind_guessed: bool,
    pub capsules: Vec<Capsule>,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    /// How many different orders there are.
    pub order_count: usize,
    /// In the coordinates of the file, in millimeters.
    pub center: [f64; 2],
    pub size: [f64; 2],
    pub metric: bool,
    pub flashes: usize,
    pub strokes: usize,
    pub regions: usize,
    pub tools: Vec<Tool>,
    /// What the user should know. Can be empty.
    pub note: String,
}
