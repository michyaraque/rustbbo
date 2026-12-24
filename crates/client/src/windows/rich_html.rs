use render::DrawList;
use ui::html::{Parsed, RunStyle, StyleSheet};
use ui::layout::Node;
use ui::paint::Align;
use ui::rich::{Fragment, Line, LineMetrics, Measure, RichLayout};

use super::html_texts::line_shift;
use super::words::Reader;
use crate::content::UiContent;
use crate::engine::text::{Antialias, FontFace, Style, TextCache};

pub const GUTTER: f64 = 2.0;
const TAB: &str = "\t";

pub struct Fonts<'a> {
    pub cache: &'a mut TextCache,
    pub antialias: Antialias,
    pub kerning: bool,
}

impl Fonts<'_> {
    pub fn style(&self, run: &RunStyle) -> Style {
        Style {
            antialias: self.antialias,
            kerning: self.kerning,
            ..Style::new(FontFace::of(&run.font_family, run.bold, run.italic), run.font_size.round() as u16, run.color)
        }
    }
}

impl Measure for Fonts<'_> {
    fn width(&mut self, style: &RunStyle, text: &str) -> f64 {
        let style = self.style(style);
        self.cache.width(style, text) as f64
    }

    fn metrics(&mut self, style: &RunStyle) -> LineMetrics {
        let leading = style.leading;
        let style = self.style(style);
        match self.cache.metrics(&style) {
            Some(m) => LineMetrics {
                ascent: m.ascent,
                descent: m.descent,
                line_gap: 0.0,
                line_height: m.ascent + m.descent + leading,
                baseline: m.baseline,
            },
            None => {
                let height = self.cache.line_height(style) as f64;
                LineMetrics { ascent: height, descent: 0.0, line_gap: 0.0, line_height: height + leading, baseline: height }
            }
        }
    }
}

pub fn base_style(ui: &UiContent, node: &Node) -> (RunStyle, Antialias, bool) {
    let spec = ui::paint::text_spec(node, &ui.theme.text);
    let r = spec.rendering;
    let antialias = match r.antialias {
        ui::text::AntiAlias::Normal => Antialias::Normal,
        ui::text::AntiAlias::Advanced => Antialias::Advanced { sharpness: r.sharpness, thickness: r.thickness },
    };
    let style = RunStyle {
        bold: spec.bold,
        italic: spec.italic,
        underline: spec.underline,
        color: spec.color,
        href: None,
        css_class: None,
        font_family: spec.face.to_string(),
        font_size: spec.size as f64,
        leading: node.var("leading").and_then(|v| v.parse().ok()).unwrap_or(0.0),
    };
    (style, antialias, spec.kerning)
}

pub fn link_style() -> StyleSheet {
    let mut sheet = StyleSheet::default();
    sheet.set("a:link", vec![("textDecoration".into(), "underline".into()), ("color".into(), "#006de0".into())]);
    sheet
}

pub struct RichText {
    layout: RichLayout,
    antialias: Antialias,
    kerning: bool,
}

impl RichText {
    pub fn new(ui: &UiContent, cache: &mut TextCache, node: &Node, html: &str, sheet: Option<&StyleSheet>, width: Option<f64>) -> Self {
        Self::with_tab_stops(ui, cache, node, (html, sheet), width, &[])
    }

    pub fn with_tab_stops(
        ui: &UiContent,
        cache: &mut TextCache,
        node: &Node,
        (html, sheet): (&str, Option<&StyleSheet>),
        width: Option<f64>,
        tab_stops: &[f64],
    ) -> Self {
        let parsed: Parsed = ui::html::parse(html, sheet);
        let (base, antialias, kerning) = base_style(ui, node);
        let runs = ui::html::resolve(&parsed, &base, sheet);
        let mut fonts = Fonts { cache, antialias, kerning };
        let width = width.map(|w| (w - 2.0 * GUTTER).max(1.0));
        let layout = ui::rich::layout_with_tab_stops(&runs, &base, width, tab_stops, &mut fonts);
        Self { layout, antialias, kerning }
    }

    pub fn aligned(mut self, align: Align, width: i32) -> Self {
        let inner = f64::from(width) - 2.0 * GUTTER;
        for line in &mut self.layout.lines {
            let end = line.fragments.iter().map(|f| f.x + f.width).fold(0.0, f64::max);
            let shift = line_shift(align, inner, end);
            for fragment in &mut line.fragments {
                fragment.x += shift;
            }
        }
        self
    }

    pub fn lines(&self) -> usize {
        self.layout.lines.len()
    }

    pub fn text_height(&self) -> f64 {
        self.layout.text_height
    }

    pub fn text_width(&self) -> f64 {
        self.layout.text_width
    }

    pub fn width(&self) -> i32 {
        (self.layout.text_width + 2.0 * GUTTER).ceil() as i32
    }

    pub fn height(&self) -> i32 {
        (self.layout.text_height + 2.0 * GUTTER).ceil() as i32
    }

    fn starts(&self) -> impl Iterator<Item = (&Line, &Fragment, usize)> {
        let (mut start, mut end) = (0, 0);
        let fragments = self.layout.lines.iter().flat_map(|line| line.fragments.iter().map(move |fragment| (line, fragment)));
        fragments.map(move |(line, fragment)| {
            start += usize::from(fragment.start > end);
            end = fragment.end;
            let own = start;
            start += fragment.text.len();
            (line, fragment, own)
        })
    }

    pub fn plain(&self) -> String {
        let mut plain = String::new();
        for (_, fragment, start) in self.starts() {
            if start > plain.len() {
                plain.push(' ');
            }
            plain.push_str(&fragment.text);
        }
        plain
    }

    pub fn read(&self, cache: &mut TextCache, out: &mut DrawList, x: i32, y: i32, reader: &Reader) {
        for (line, fragment, start) in self.starts() {
            let fonts = Fonts { cache, antialias: self.antialias, kerning: self.kerning };
            let style = fonts.style(&fragment.style);
            let baseline = y as f64 + GUTTER + line.y + line.metrics.baseline;
            let at = ((x as f64 + GUTTER + fragment.x).round() as f32, baseline as f32 - fonts.cache.ascent(style));
            reader.line(cache, out, style, at, (&fragment.text, start));
        }
    }

    pub fn draw(&self, cache: &mut TextCache, out: &mut DrawList, x: i32, y: i32) {
        let fonts = Fonts { cache, antialias: self.antialias, kerning: self.kerning };
        for line in &self.layout.lines {
            let baseline = y as f64 + GUTTER + line.y + line.metrics.baseline;
            for fragment in line.fragments.iter().filter(|f| f.text != TAB) {
                let style = fonts.style(&fragment.style);
                let fx = (x as f64 + GUTTER + fragment.x).round() as f32;
                let top = baseline as f32 - fonts.cache.ascent(style);
                fonts.cache.draw(out, style, fx, top, &fragment.text);
                if fragment.style.underline && !fragment.text.trim().is_empty() {
                    fonts.cache.underline(out, style, fx, top, fragment.width as f32);
                }
            }
        }
    }

    pub fn link_at(&self, x: i32, y: i32) -> Option<&str> {
        let (local_x, local_y) = (x as f64 - GUTTER, y as f64 - GUTTER);
        let line = self.layout.lines.iter().find(|l| local_y >= l.y && local_y < l.y + l.height)?;
        let fragment = line.fragments.iter().find(|f| local_x >= f.x && local_x < f.x + f.width)?;
        fragment.style.href.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_are_underlined_in_the_reference_colour() {
        let sheet = link_style();
        assert_eq!(sheet.property("a:link", "color"), Some("#006de0"));
        assert_eq!(sheet.property("a:link", "textDecoration"), Some("underline"));
    }
}
