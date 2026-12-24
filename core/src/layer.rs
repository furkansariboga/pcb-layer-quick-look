//! What a file is for: from its X2 attributes, or else from its name.

use crate::model::Lang;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Top,
    Bottom,
    /// The number of the layer, or 0.
    Inner(u32),
    Unknown,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    Copper(Side),
    Mask(Side),
    Silk(Side),
    Paste(Side),
    Outline,
    Drill,
    PlatedDrill,
    UnplatedDrill,
    Drawing,
    #[default]
    Other,
}

pub const BACKGROUND: [[u8; 3]; 2] = [[255, 255, 255], [24, 27, 31]];

/// For the tools of a drill file: on light and on dark.
const TOOL_COLORS: [[[u8; 3]; 2]; 10] = [
    [[0x1F, 0x6F, 0xC4], [0x5A, 0xA9, 0xF2]],
    [[0xD3, 0x5A, 0x12], [0xFF, 0x96, 0x4F]],
    [[0x1B, 0x8A, 0x5A], [0x46, 0xC9, 0x8E]],
    [[0xB8, 0x2E, 0x62], [0xF2, 0x70, 0xA0]],
    [[0x7A, 0x4F, 0xC8], [0xB0, 0x90, 0xF5]],
    [[0x9A, 0x74, 0x00], [0xE8, 0xC2, 0x3A]],
    [[0x0B, 0x86, 0x94], [0x3F, 0xC6, 0xD6]],
    [[0xC0, 0x39, 0x2B], [0xF5, 0x7F, 0x72]],
    [[0x5E, 0x7D, 0x12], [0xA9, 0xCE, 0x4C]],
    [[0x5C, 0x66, 0x70], [0xAE, 0xB9, 0xC4]],
];
pub const TOOL_COLOR_COUNT: usize = TOOL_COLORS.len();

impl Kind {
    /// The first color is for the layer, the others are for tools.
    pub fn palette(self, dark: bool) -> Vec<[u8; 3]> {
        use Side::*;
        let [light_color, dark_color] = match self {
            Kind::Copper(Top | Unknown) => [[0xB9, 0x5A, 0x1C], [0xE8, 0x93, 0x52]],
            Kind::Copper(Bottom) => [[0x2B, 0x67, 0xB5], [0x62, 0xA0, 0xEC]],
            Kind::Copper(Inner(_)) => [[0x93, 0x74, 0x08], [0xDD, 0xBB, 0x48]],
            Kind::Mask(Bottom) => [[0x0E, 0x7F, 0x86], [0x3C, 0xBC, 0xC4]],
            Kind::Mask(_) => [[0x1C, 0x86, 0x52], [0x43, 0xBF, 0x83]],
            Kind::Silk(Bottom) => [[0x6B, 0x4C, 0x9A], [0xC9, 0xB3, 0xEE]],
            Kind::Silk(_) => [[0x3B, 0x3F, 0x45], [0xF1, 0xEF, 0xE4]],
            Kind::Paste(_) => [[0x74, 0x7D, 0x87], [0xA9, 0xB3, 0xBE]],
            Kind::Outline => [[0xA8, 0x7D, 0x00], [0xF4, 0xC9, 0x3A]],
            Kind::Drawing => [[0x4A, 0x55, 0x61], [0xC3, 0xCC, 0xD6]],
            Kind::Drill | Kind::PlatedDrill | Kind::UnplatedDrill => TOOL_COLORS[0],
            Kind::Other => [[0x7A, 0x3E, 0xA6], [0xC2, 0x8E, 0xE8]],
        };
        let pick = |c: &[[u8; 3]; 2]| c[usize::from(dark)];
        std::iter::once(pick(&[light_color, dark_color])).chain(TOOL_COLORS.iter().map(pick)).collect()
    }

    pub fn label(self, lang: Lang) -> String {
        let sided = |side: Side, en: &str, tr: &str| match side {
            Side::Top => lang.pick(&format!("Top {en}"), &format!("Üst {tr}")),
            Side::Bottom => lang.pick(&format!("Bottom {en}"), &format!("Alt {tr}")),
            Side::Inner(0) => lang.pick(&format!("Inner {en}"), &format!("İç {tr}")),
            Side::Inner(n) => lang.pick(&format!("Inner {en}, layer {n}"), &format!("İç {tr}, katman {n}")),
            Side::Unknown => capital(&lang.pick(en, tr)),
        };
        match self {
            Kind::Copper(s) => sided(s, "copper", "bakır"),
            Kind::Mask(s) => sided(s, "solder mask", "lehim maskesi"),
            Kind::Silk(s) => sided(s, "silkscreen", "serigrafi"),
            Kind::Paste(s) => sided(s, "solder paste", "lehim pastası"),
            Kind::Outline => lang.pick("Board outline", "Kart sınırı"),
            Kind::Drill => lang.pick("Drill file", "Delik dosyası"),
            Kind::PlatedDrill => lang.pick("Plated holes", "Kaplamalı delikler"),
            Kind::UnplatedDrill => lang.pick("Non-plated holes", "Kaplamasız delikler"),
            Kind::Drawing => lang.pick("Drawing", "Teknik çizim"),
            Kind::Other => lang.pick("Circuit board layer", "Devre kartı katmanı"),
        }
    }

    /// From the values of the X2 attribute .FileFunction.
    pub fn from_file_function(values: &[&str]) -> Option<Kind> {
        let side = || {
            values.iter().skip(1).find_map(|v| match *v {
                "Top" => Some(Side::Top),
                "Bot" => Some(Side::Bottom),
                _ => None,
            })
        };
        let some = side().unwrap_or(Side::Unknown);
        Some(match *values.first()? {
            "Copper" => {
                let layer = values.get(1).and_then(|v| v.strip_prefix('L')).and_then(|v| v.parse().ok()).unwrap_or(0);
                let inner = values.contains(&"Inr");
                Kind::Copper(side().unwrap_or(if inner { Side::Inner(layer) } else { Side::Unknown }))
            }
            "Soldermask" => Kind::Mask(some),
            "Legend" => Kind::Silk(some),
            "Paste" => Kind::Paste(some),
            "Profile" => Kind::Outline,
            "Plated" => Kind::PlatedDrill,
            "NonPlated" => Kind::UnplatedDrill,
            "MixedPlating" => Kind::Drill,
            "Drillmap" | "FabricationDrawing" | "AssemblyDrawing" | "ArrayDrawing" | "OtherDrawing" | "Vcutmap" | "Viafill" => Kind::Drawing,
            _ => return None,
        })
    }

    /// From common extensions and the names that well-known programs give.
    pub fn from_name(name: &str) -> Option<Kind> {
        use Side::*;
        let name = name.to_lowercase();
        let (stem, extension) = name.rsplit_once('.').unwrap_or((&name, ""));
        let by_extension = match extension {
            "gtl" | "cmp" => Some(Kind::Copper(Top)),
            "gbl" | "sol" => Some(Kind::Copper(Bottom)),
            "gts" | "stc" => Some(Kind::Mask(Top)),
            "gbs" | "sts" => Some(Kind::Mask(Bottom)),
            "gto" | "plc" => Some(Kind::Silk(Top)),
            "gbo" | "pls" => Some(Kind::Silk(Bottom)),
            "gtp" | "crc" => Some(Kind::Paste(Top)),
            "gbp" | "crs" => Some(Kind::Paste(Bottom)),
            "gko" | "gm1" | "gml" => Some(Kind::Outline),
            e => e.strip_prefix('g').and_then(|n| n.parse().ok()).filter(|n| (1..=99).contains(n)).map(|n| Kind::Copper(Inner(n))),
        };
        if by_extension.is_some() {
            return by_extension;
        }
        let words: Vec<&str> = stem.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
        let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
        let side = if has(&["f", "top", "front"]) {
            Top
        } else if has(&["b", "bot", "bottom", "back"]) {
            Bottom
        } else {
            Unknown
        };
        let inner = words.iter().find_map(|w| w.strip_prefix("in").or(w.strip_prefix("inner"))?.parse().ok());
        if has(&["mask", "soldermask"]) {
            Some(Kind::Mask(side))
        } else if has(&["paste", "solderpaste", "pastemask"]) {
            Some(Kind::Paste(side))
        } else if has(&["silks", "silk", "silkscreen", "legend"]) {
            Some(Kind::Silk(side))
        } else if words.windows(2).any(|w| w == ["edge", "cuts"]) || has(&["outline", "profile", "boardoutline"]) {
            Some(Kind::Outline)
        } else if has(&["cu", "copper"]) {
            Some(Kind::Copper(inner.map_or(side, Inner)))
        } else if has(&["fab", "courtyard", "crtyd", "drl_map", "drill_map"]) {
            Some(Kind::Drawing)
        } else {
            None
        }
    }

    /// The same for drill files.
    pub fn drill_from_name(name: &str) -> Option<Kind> {
        let name = name.to_lowercase();
        let has = |list: &[&str]| name.split(|c: char| !c.is_alphanumeric()).any(|w| list.contains(&w));
        if has(&["npth", "nonplated"]) {
            Some(Kind::UnplatedDrill)
        } else if has(&["pth", "plated"]) {
            Some(Kind::PlatedDrill)
        } else {
            None
        }
    }
}

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map(|c| c.to_uppercase().chain(letters).collect()).unwrap_or_default()
}
