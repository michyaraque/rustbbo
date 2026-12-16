use ahash::AHashMap;
use render::{DrawList, Quad, Region, Renderer, TexRect};
use swash::scale::image::Content;
use swash::scale::{Render, ScaleContext, Source, StrikeWith};
use swash::zeno::Format;
use swash::{FontRef, GlyphId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontFace {
    Volter,
    VolterBold,
    Ubuntu,
    UbuntuBold,
}

impl FontFace {
    pub const ALL: [FontFace; 4] = [FontFace::Volter, FontFace::VolterBold, FontFace::Ubuntu, FontFace::UbuntuBold];

    pub fn asset(self) -> &'static str {
        match self {
            FontFace::Volter => "volter",
            FontFace::VolterBold => "volterb",
            FontFace::Ubuntu => "ubuntu_regular",
            FontFace::UbuntuBold => "ubuntu_bold",
        }
    }

    fn pixel_font(self) -> bool {
        matches!(self, FontFace::Volter | FontFace::VolterBold)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct GlyphKey {
    face: FontFace,
    ch: char,
    size: u16,
}

#[derive(Debug, Clone, Copy)]
struct Glyph {
    tex: Option<TexRect>,
    left: i16,
    top: i16,
    advance: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct Style {
    pub face: FontFace,
    pub size: u16,
    pub color: u32,
    pub alpha: u8,
}

impl Style {
    pub const fn new(face: FontFace, size: u16, color: u32) -> Self {
        Self { face, size, color, alpha: 255 }
    }
}

struct FontData {
    bytes: Vec<u8>,
    offset: u32,
    key: swash::CacheKey,
}

impl FontData {
    fn font(&self) -> FontRef<'_> {
        FontRef { data: &self.bytes, offset: self.offset, key: self.key }
    }
}

#[derive(Default)]
pub struct TextCache {
    fonts: AHashMap<FontFace, FontData>,
    glyphs: AHashMap<GlyphKey, Glyph>,
    pending: Vec<(GlyphKey, u32, u32, Vec<u8>)>,
    regions: Vec<Region>,
    context: ScaleContext,
    pub white: TexRect,
}

const CONTRAST: f32 = 2.4;

fn sharpen(a: u8) -> u8 {
    (((a as f32 / 255.0 - 0.5) * CONTRAST + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8
}

fn coverage_to_rgba(content: Content, data: &[u8], pixel_font: bool) -> Vec<u8> {
    let alpha = |a: u8| if pixel_font { if a >= 128 { 255 } else { 0 } } else { sharpen(a) };
    match content {
        Content::Mask => data.iter().flat_map(|&a| [alpha(a); 4]).collect(),
        Content::SubpixelMask => data.as_chunks::<4>().0.iter().flat_map(|p| [alpha(p[1]); 4]).collect(),
        Content::Color => data.to_vec(),
    }
}

impl TextCache {
    pub fn add_font(&mut self, face: FontFace, data: &[u8]) -> Result<(), String> {
        let font = FontRef::from_index(data, 0).ok_or("not a font")?;
        let (offset, key) = (font.offset, font.key);
        self.fonts.insert(face, FontData { bytes: data.to_vec(), offset, key });
        Ok(())
    }

    pub fn is_ready(&self, face: FontFace) -> bool {
        self.fonts.contains_key(&face)
    }

    fn glyph(&mut self, key: GlyphKey) -> Option<Glyph> {
        if let Some(g) = self.glyphs.get(&key) {
            return Some(*g);
        }
        let data = self.fonts.get(&key.face)?;
        let font = data.font();
        let id: GlyphId = font.charmap().map(key.ch);
        let advance = font.glyph_metrics(&[]).scale(key.size as f32).advance_width(id).round();
        let mut scaler = self.context.builder(font).size(key.size as f32).hint(true).build();
        let image = Render::new(&[
            Source::ColorOutline(0),
            Source::ColorBitmap(StrikeWith::BestFit),
            Source::Bitmap(StrikeWith::ExactSize),
            Source::Outline,
        ])
        .format(Format::Alpha)
        .render(&mut scaler, id);
        let mut glyph = Glyph { tex: None, left: 0, top: 0, advance };
        if let Some(image) = image.filter(|i| i.placement.width > 0 && i.placement.height > 0) {
            let p = image.placement;
            glyph.left = p.left as i16;
            glyph.top = -p.top as i16;
            let rgba = coverage_to_rgba(image.content, &image.data, key.face.pixel_font());
            self.pending.push((key, p.width, p.height, rgba));
        }
        self.glyphs.insert(key, glyph);
        Some(glyph)
    }

    pub fn upload(&mut self, renderer: &mut Renderer) {
        for (key, w, h, rgba) in self.pending.drain(..) {
            if let Some(region) = renderer.upload(w, h, &rgba) {
                if let Some(g) = self.glyphs.get_mut(&key) {
                    g.tex = Some(region.rect);
                }
                self.regions.push(region);
            }
        }
    }

    fn metrics(&self, style: Style) -> Option<swash::Metrics> {
        Some(self.fonts.get(&style.face)?.font().metrics(&[]).scale(style.size as f32))
    }

    pub fn line_height(&self, style: Style) -> f32 {
        self.metrics(style).map_or(style.size as f32 * 1.3, |m| (m.ascent + m.descent + m.leading).round())
    }

    pub fn ascent(&self, style: Style) -> f32 {
        self.metrics(style).map_or(style.size as f32, |m| m.ascent.round())
    }

    pub fn width(&mut self, style: Style, text: &str) -> f32 {
        text.chars().filter_map(|ch| self.glyph(GlyphKey { face: style.face, ch, size: style.size })).map(|g| g.advance).sum()
    }

    pub fn draw(&mut self, out: &mut DrawList, style: Style, x: f32, y: f32, text: &str) -> f32 {
        let baseline = (y + self.ascent(style)).round();
        let mut pen = x.round();
        for ch in text.chars() {
            let Some(g) = self.glyph(GlyphKey { face: style.face, ch, size: style.size }) else { continue };
            if let Some(tex) = g.tex {
                out.push(Quad::sprite(tex, pen + g.left as f32, baseline + g.top as f32, false).tint(style.color, style.alpha));
            }
            pen += g.advance;
        }
        pen - x.round()
    }

    pub fn underline(&mut self, out: &mut DrawList, style: Style, x: f32, y: f32, width: f32) {
        let line = (y + self.ascent(style)).round() + 1.0;
        out.push(Quad::sprite(self.white, x.round(), line, false).scaled(width.round(), 1.0).tint(style.color, style.alpha));
    }

    pub fn glyph_count(&self) -> usize {
        self.glyphs.len()
    }
}
