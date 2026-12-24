use std::borrow::Cow;

use ahash::AHashMap;
use assets::cache::{ByteLru, Weigh};
use render::{DrawList, Quad, Region, Renderer, TexRect};
use text::{ColorType, Font, Options, Quality};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontFace {
    Volter,
    VolterBold,
    Ubuntu,
    UbuntuBold,
    UbuntuItalic,
    UbuntuBoldItalic,
    UbuntuThick,
}

impl FontFace {
    pub const ALL: [FontFace; 6] = [
        FontFace::Volter,
        FontFace::VolterBold,
        FontFace::Ubuntu,
        FontFace::UbuntuBold,
        FontFace::UbuntuItalic,
        FontFace::UbuntuBoldItalic,
    ];

    pub fn of(family: &str, bold: bool, italic: bool) -> FontFace {
        let names = |word: &str| family.as_bytes().windows(word.len()).any(|part| part.eq_ignore_ascii_case(word.as_bytes()));
        if names("thick") {
            return FontFace::UbuntuThick;
        }
        let bold = bold || names("bold");
        match (names("volter"), bold, italic) {
            (true, false, _) => FontFace::Volter,
            (true, true, _) => FontFace::VolterBold,
            (false, false, false) => FontFace::Ubuntu,
            (false, true, false) => FontFace::UbuntuBold,
            (false, false, true) => FontFace::UbuntuItalic,
            (false, true, true) => FontFace::UbuntuBoldItalic,
        }
    }

    pub fn bold(self) -> FontFace {
        match self {
            FontFace::Volter | FontFace::VolterBold => FontFace::VolterBold,
            FontFace::Ubuntu | FontFace::UbuntuBold => FontFace::UbuntuBold,
            FontFace::UbuntuItalic | FontFace::UbuntuBoldItalic => FontFace::UbuntuBoldItalic,
            FontFace::UbuntuThick => FontFace::UbuntuThick,
        }
    }

    pub fn asset(self) -> &'static str {
        match self {
            FontFace::Volter => "volter_air51",
            FontFace::VolterBold => "volterb_air51",
            FontFace::Ubuntu => "ubuntu_regular_air51",
            FontFace::UbuntuBold => "ubuntu_bold_air51",
            FontFace::UbuntuItalic => "ubuntu_italic_air51",
            FontFace::UbuntuBoldItalic => "ubuntu_bold_italic_air51",
            FontFace::UbuntuThick => "ubuntuThick_bold_air51",
        }
    }

    fn pixel_font(self) -> bool {
        matches!(self, FontFace::Volter | FontFace::VolterBold)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Antialias {
    Normal,
    Advanced { sharpness: i16, thickness: i16 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Twips(i16);

impl Twips {
    const PER_PIXEL: f64 = 20.0;

    pub fn of_pixels(pixels: f32) -> Self {
        Self((f64::from(pixels) * Self::PER_PIXEL).round_ties_even() as i16)
    }

    fn pixels(self) -> f64 {
        f64::from(self.0) / Self::PER_PIXEL
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Style {
    pub face: FontFace,
    pub size: u16,
    pub color: u32,
    pub alpha: u8,
    pub antialias: Antialias,
    pub align: Align,
    pub kerning: bool,
    pub letter_spacing: Twips,
    pub leading: f32,
}

impl Style {
    pub const fn new(face: FontFace, size: u16, color: u32) -> Self {
        let antialias = Antialias::Advanced { sharpness: 0, thickness: 0 };
        Self { face, size, color, alpha: 255, antialias, align: Align::Left, kerning: false, letter_spacing: Twips(0), leading: 0.0 }
    }

    pub const fn with_antialias(self, antialias: Antialias) -> Self {
        Self { antialias, ..self }
    }

    fn antialias(&self) -> Antialias {
        match self.antialias {
            Antialias::Normal if !self.face.pixel_font() => Antialias::Advanced { sharpness: 0, thickness: 0 },
            other => other,
        }
    }

    fn options(&self) -> Options {
        let antialias = match self.antialias() {
            Antialias::Normal => text::Antialias::Normal,
            Antialias::Advanced { sharpness, thickness } => {
                text::Antialias::Advanced { sharpness: sharpness as f64, thickness: thickness as f64 }
            }
        };
        let align = match self.align {
            Align::Left => text::Align::Left,
            Align::Center => text::Align::Center,
            Align::Right => text::Align::Right,
        };
        Options {
            color: self.color & 0xFF_FFFF,
            align,
            kerning: self.kerning,
            letter_spacing: if self.face.pixel_font() { 0.0 } else { self.letter_spacing.pixels() },
            quality: Quality::Low,
            ..Options::new(self.size as u32, antialias)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct TextKey(u64);

struct Width(f32, usize);

impl Weigh for Width {
    fn weight(&self) -> usize {
        self.1
    }
}

struct Run {
    region: Region,
    baseline: f32,
    text_width: f32,
}

impl Weigh for Run {
    fn weight(&self) -> usize {
        self.region.rect.w as usize * self.region.rect.h as usize * 4
    }
}

struct Pending {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    baseline: f32,
    text_width: f32,
    slot: u16,
}

pub const PENDING_PAGE: u16 = u16::MAX;
const CARET_BLINK_SECONDS: f64 = 0.5;

const RUN_BUDGET: usize = 4 * 1024 * 1024;
const WIDTH_BUDGET: usize = 256 * 1024;

pub struct TextCache {
    fonts: AHashMap<FontFace, Font>,
    runs: ByteLru<TextKey, Run>,
    widths: ByteLru<TextKey, Width>,
    pending: AHashMap<TextKey, Pending>,
    hasher: ahash::RandomState,
    retired: Vec<Region>,
    resolved: Vec<(u16, TexRect)>,
    next_slot: u16,
    epoch: u64,
    rasterized: u64,
    caret_reset: f64,
    pub caret_visible: bool,
    pub white: TexRect,
    pub field: crate::windows::editing::FieldState,
    pub words: crate::windows::words::Words,
}

impl Default for TextCache {
    fn default() -> Self {
        Self {
            fonts: AHashMap::new(),
            runs: ByteLru::new(RUN_BUDGET),
            widths: ByteLru::new(WIDTH_BUDGET),
            pending: AHashMap::new(),
            hasher: ahash::RandomState::new(),
            retired: Vec::new(),
            resolved: Vec::new(),
            next_slot: 0,
            epoch: 0,
            rasterized: 0,
            caret_reset: 0.0,
            caret_visible: true,
            white: TexRect::default(),
            field: Default::default(),
            words: Default::default(),
        }
    }
}

fn js_round(x: f32) -> f32 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

fn supported<'a>(font: &Font, text: &'a str) -> Cow<'a, str> {
    let fits = |c: char| c.encode_utf16(&mut [0; 2]).iter().all(|&u| font.supports(u as u32));
    if text.chars().all(fits) {
        return Cow::Borrowed(text);
    }
    let fallback = if fits('?') { "?" } else { "" };
    Cow::Owned(text.chars().map(|c| if fits(c) { c.to_string() } else { fallback.to_string() }).collect())
}

impl TextCache {
    pub fn add_font(&mut self, face: FontFace, font: Font) {
        self.fonts.insert(face, font);
        self.widths = ByteLru::new(WIDTH_BUDGET);
        self.epoch += 1;
    }

    pub fn forget_drawings(&mut self) {
        self.retired.extend(self.runs.set_budget(0).into_iter().map(|(_, run)| run.region));
        self.runs.set_budget(RUN_BUDGET);
        self.epoch += 1;
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    pub fn rasterized(&self) -> u64 {
        self.rasterized
    }

    pub fn resident_bytes(&self) -> usize {
        self.runs.used() + self.widths.used()
    }

    pub fn is_ready(&self, face: FontFace) -> bool {
        self.fonts.contains_key(&face)
    }

    pub fn metrics(&self, style: &Style) -> Option<text::FieldMetrics> {
        Some(text::field_metrics(self.fonts.get(&style.face)?, &style.options()))
    }

    pub fn line_height(&self, style: Style) -> f32 {
        self.metrics(&style).map_or(style.size as f32 * 1.3, |m| m.line_height as f32) + style.leading
    }

    pub fn ascent(&self, style: Style) -> f32 {
        self.metrics(&style).map_or(style.size as f32, |m| m.baseline as f32)
    }

    pub fn width(&mut self, style: Style, text: &str) -> f32 {
        let Some(font) = self.fonts.get(&style.face) else { return 0.0 };
        let key = self.key(&style, text, None);
        if let Some(w) = self.widths.get(&key) {
            return w.0;
        }
        let width = text::measure(font, &supported(font, text), &style.options()).map_or(0.0, |l| l.text_width as f32);
        self.widths.insert(key, Width(width, text.len() + 64));
        width
    }

    pub fn stops(&mut self, style: Style, text: &str, out: &mut Vec<f32>) {
        out.clear();
        let measured = self.fonts.get(&style.face).and_then(|font| {
            let shown = supported(font, text);
            let layout = text::measure(font, &shown, &style.options()).ok()?;
            (shown.encode_utf16().count() == layout.placements.len() && shown.chars().count() == text.chars().count()).then(|| {
                let mut unit = 0;
                for c in shown.chars() {
                    out.push((layout.placements[unit].pen_x * 20.0).floor() as f32 / 20.0);
                    unit += c.len_utf16();
                }
                out.push(layout.text_width as f32);
            })
        });
        if measured.is_none() {
            out.clear();
            out.push(0.0);
            for (i, c) in text.char_indices() {
                out.push(self.width(style, &text[..i + c.len_utf8()]));
            }
        }
    }

    fn key(&self, style: &Style, text: &str, tone: Option<ColorType>) -> TextKey {
        TextKey(self.hasher.hash_one((style.face, style.size, style.antialias(), style.align, style.kerning, style.letter_spacing, text, tone)))
    }

    fn rasterize(&mut self, key: TextKey, style: &Style, text: &str) -> Option<&Pending> {
        if self.pending.contains_key(&key) {
            return self.pending.get(&key);
        }
        let font = self.fonts.get(&style.face)?;
        let bitmap = match text::render(font, &supported(font, text), &style.options()) {
            Ok(b) => b,
            Err(e) => {
                log::debug!("native text of {} characters: {e}", text.chars().count());
                return None;
            }
        };
        let rgba = bitmap.alpha().flat_map(|a| [a; 4]).collect();
        let text_width = bitmap.layout.text_width as f32;
        let slot = self.next_slot;
        self.next_slot = self.next_slot.wrapping_add(1);
        let pending = Pending { width: bitmap.width, height: bitmap.height, rgba, baseline: bitmap.baseline() as f32, text_width, slot };
        self.rasterized += 1;
        self.pending.insert(key, pending);
        self.pending.get(&key)
    }

    pub fn draw(&mut self, out: &mut DrawList, style: Style, x: f32, y: f32, text: &str) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let key = self.key(&style, text, Some(ColorType::of(style.color & 0xFF_FFFF)));
        let pen = y + self.ascent(style);
        if let Some(run) = self.runs.get(&key) {
            let quad = Quad::sprite(run.region.rect, js_round(x - 2.0), js_round(pen - run.baseline), false);
            out.push(quad.tint(style.color & 0xFF_FFFF, style.alpha));
            return run.text_width;
        }
        let Some(p) = self.rasterize(key, &style, text) else { return 0.0 };
        let tex = TexRect { page: PENDING_PAGE, x: p.slot, y: 0, w: p.width as u16, h: p.height as u16 };
        let quad = Quad::sprite(tex, js_round(x - 2.0), js_round(pen - p.baseline), false);
        let text_width = p.text_width;
        out.push(quad.tint(style.color & 0xFF_FFFF, style.alpha));
        text_width
    }

    pub fn underline(&mut self, out: &mut DrawList, style: Style, x: f32, y: f32, width: f32) {
        let line = js_round(y + self.ascent(style)) + 1.0;
        out.push(Quad::sprite(self.white, js_round(x), line, false).scaled(width.ceil(), 1.0).tint(style.color, style.alpha));
    }

    pub fn upload(&mut self, renderer: &mut Renderer) {
        for region in self.retired.drain(..) {
            renderer.free(region);
        }
        for (key, p) in self.pending.drain() {
            let Some(region) = renderer.upload(p.width, p.height, &p.rgba) else { continue };
            self.resolved.push((p.slot, region.rect));
            let run = Run { region, baseline: p.baseline, text_width: p.text_width };
            let retired = self.retired.len();
            self.retired.extend(self.runs.insert(key, run).into_iter().map(|(_, r)| r.region));
            if self.retired.len() > retired {
                self.epoch += 1;
            }
        }
    }

    pub fn reset_caret(&mut self, now: f64) {
        self.caret_reset = now;
        self.caret_visible = true;
    }

    pub fn blink(&mut self, now: f64) {
        self.caret_visible = (((now - self.caret_reset).max(0.0) / CARET_BLINK_SECONDS) as u64).is_multiple_of(2);
    }

    pub fn patch(&mut self, list: &mut DrawList) {
        if self.resolved.is_empty() {
            return;
        }
        for q in list.quads.iter_mut().filter(|q| q.tex.page == PENDING_PAGE) {
            if let Some(&(_, rect)) = self.resolved.iter().find(|(slot, _)| *slot == q.tex.x) {
                q.tex = rect;
            }
        }
        self.resolved.clear();
        self.next_slot = 0;
    }
}
