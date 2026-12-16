use ahash::AHashMap;
use fontdue::{Font, FontSettings};
use render::{DrawList, Quad, Region, Renderer, TexRect};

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

    fn crisp(self) -> bool {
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

pub struct TextCache {
    fonts: AHashMap<FontFace, Font>,
    glyphs: AHashMap<GlyphKey, Glyph>,
    pending: Vec<(GlyphKey, u32, u32, Vec<u8>)>,
    regions: Vec<Region>,
}

impl Default for TextCache {
    fn default() -> Self {
        Self { fonts: AHashMap::new(), glyphs: AHashMap::new(), pending: Vec::new(), regions: Vec::new() }
    }
}

impl TextCache {
    pub fn add_font(&mut self, face: FontFace, data: &[u8]) -> Result<(), String> {
        let font = Font::from_bytes(data, FontSettings::default()).map_err(|e| e.to_string())?;
        self.fonts.insert(face, font);
        Ok(())
    }

    pub fn is_ready(&self, face: FontFace) -> bool {
        self.fonts.contains_key(&face)
    }

    fn glyph(&mut self, key: GlyphKey) -> Option<Glyph> {
        if let Some(g) = self.glyphs.get(&key) {
            return Some(*g);
        }
        if self.pending.iter().any(|p| p.0 == key) {
            return None;
        }
        let font = self.fonts.get(&key.face)?;
        let (m, mut coverage) = font.rasterize(key.ch, key.size as f32);
        let glyph = Glyph { tex: None, left: m.xmin as i16, top: -(m.height as i32 + m.ymin) as i16, advance: m.advance_width };
        if m.width == 0 || m.height == 0 {
            self.glyphs.insert(key, glyph);
            return Some(glyph);
        }
        if key.face.crisp() {
            coverage.iter_mut().for_each(|c| *c = if *c >= 96 { 255 } else { 0 });
        }
        let rgba = coverage.iter().flat_map(|&a| [a, a, a, a]).collect();
        self.glyphs.insert(key, glyph);
        self.pending.push((key, m.width as u32, m.height as u32, rgba));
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

    pub fn line_height(&self, style: Style) -> f32 {
        self.fonts
            .get(&style.face)
            .and_then(|f| f.horizontal_line_metrics(style.size as f32))
            .map_or(style.size as f32 * 1.3, |m| m.new_line_size)
    }

    pub fn ascent(&self, style: Style) -> f32 {
        self.fonts.get(&style.face).and_then(|f| f.horizontal_line_metrics(style.size as f32)).map_or(style.size as f32, |m| m.ascent)
    }

    pub fn width(&mut self, style: Style, text: &str) -> f32 {
        text.chars().filter_map(|ch| self.glyph(GlyphKey { face: style.face, ch, size: style.size })).map(|g| g.advance.round()).sum()
    }

    pub fn draw(&mut self, out: &mut DrawList, style: Style, x: f32, y: f32, text: &str) -> f32 {
        let baseline = (y + self.ascent(style)).round();
        let mut pen = x.round();
        for ch in text.chars() {
            let Some(g) = self.glyph(GlyphKey { face: style.face, ch, size: style.size }) else { continue };
            if let Some(tex) = g.tex {
                out.push(Quad::sprite(tex, pen + g.left as f32, baseline + g.top as f32, false).tint(style.color, style.alpha));
            }
            pen += g.advance.round();
        }
        pen - x
    }

    pub fn glyph_count(&self) -> usize {
        self.glyphs.len()
    }
}
