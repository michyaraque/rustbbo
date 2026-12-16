mod adf;
mod bundle;
mod csm;
mod imp1;
mod layout;
mod normal;
mod num;
mod render;
mod setup;

pub use bundle::Font;
pub use csm::ColorType;
pub use layout::{Layout, LineMetrics, Placement};
pub use render::Bitmap;

use num::{floor_twips, js_round, round_ties_even};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Json(String),
    Bundle(&'static str),
    MissingGlyph(u32),
    Unsupported(&'static str),
    TooLong,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Json(e) => write!(f, "native font bundle json: {e}"),
            Error::Bundle(e) => write!(f, "native font bundle: {e}"),
            Error::MissingGlyph(c) => write!(f, "native font has no glyph for U+{c:04X}"),
            Error::Unsupported(e) => write!(f, "unsupported native text: {e}"),
            Error::TooLong => f.write_str("text run is too long for native rendering"),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Antialias {
    Normal,
    Advanced { sharpness: f64, thickness: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Quality {
    High,
    Low,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Options {
    pub size: u32,
    pub color: u32,
    pub antialias: Antialias,
    pub align: Align,
    pub kerning: bool,
    pub letter_spacing: f64,
    pub quality: Quality,
    pub underline: bool,
}

impl Options {
    pub const fn new(size: u32, antialias: Antialias) -> Self {
        Self { size, color: 0, antialias, align: Align::Left, kerning: true, letter_spacing: 0.0, quality: Quality::High, underline: false }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FieldMetrics {
    pub ascent: f64,
    pub descent: f64,
    pub line_height: f64,
    pub baseline: f64,
}

pub fn field_metrics(font: &Font, options: &Options) -> FieldMetrics {
    let em = font.em_square as f64;
    let size = options.size as f64;
    let ascent = floor_twips(font.ascent * size / em);
    let descent = floor_twips(font.descent * size / em);
    let top = match (options.antialias, options.quality) {
        (Antialias::Normal, Quality::High) => js_round((ascent + 2.0) * 4.0) / 4.0,
        _ => round_ties_even(ascent + 2.0),
    };
    FieldMetrics { ascent, descent, line_height: ascent + descent, baseline: top - 2.0 }
}

pub fn measure(font: &Font, text: &str, options: &Options) -> Result<Layout, Error> {
    let units: Vec<u16> = text.encode_utf16().collect();
    render::check(font, &units, options)?;
    render::layout(font, &units, options)
}

pub fn render(font: &Font, text: &str, options: &Options) -> Result<Bitmap, Error> {
    render::render(font, text, options)
}
