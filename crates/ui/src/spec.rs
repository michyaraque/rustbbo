use crate::layout::Node;
use crate::param::{ALIGN_CENTER, ALIGN_RIGHT, H_CENTER};
use crate::style::Etching;
use crate::text::{AntiAlias, EtchingPosition, Rendering, TextStyles};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextSpec<'a> {
    pub face: &'a str,
    pub size: u16,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub kerning: bool,
    pub color: u32,
    pub align: Align,
    pub field_align: Align,
    pub rendering: Rendering,
    pub etching: Option<Etching>,
    pub caret: bool,
    pub wrap: bool,
    pub multiline: bool,
    pub alpha: f32,
}

pub(crate) fn hex(value: &str) -> Option<u32> {
    u32::from_str_radix(value.trim().trim_start_matches("0x"), 16).ok()
}

pub fn text_spec<'a>(node: &'a Node, styles: &'a TextStyles) -> TextSpec<'a> {
    let base = node.var("text_style").and_then(|n| styles.get(n)).unwrap_or_else(|| styles.for_element(node.style));
    let centered_label = &*node.kind == "label" && node.params & H_CENTER == H_CENTER;
    let align = match (node.var("auto_size"), node.params & ALIGN_CENTER) {
        _ if centered_label => Align::Center,
        (Some("center"), _) | (_, ALIGN_CENTER) => Align::Center,
        (Some("right"), _) | (_, ALIGN_RIGHT) => Align::Right,
        _ => Align::Left,
    };
    let label = &*node.kind == "label";
    let etching = node.var("etching_color").and_then(hex).or(base.etching_color).filter(|c| c >> 24 != 0).and_then(|argb| {
        let position = match node.var("etching_position") {
            Some(name) => EtchingPosition::parse(name),
            None => Some(base.etching_position.unwrap_or(EtchingPosition::BOTTOM)),
        }?;
        let argb = if label { argb | 0xFF00_0000 } else { argb };
        Some(Etching { argb, dx: position.dx, dy: position.dy })
    });
    let field_align = match node.var("auto_size") {
        Some("center") if !label => Align::Center,
        Some("right") if !label => Align::Right,
        _ => Align::Left,
    };
    let rendering = Rendering {
        antialias: AntiAlias::Advanced,
        sharpness: node.var("sharpness").and_then(|v| v.parse().ok()).unwrap_or(base.rendering.sharpness),
        thickness: node.var("thickness").and_then(|v| v.parse().ok()).unwrap_or(base.rendering.thickness),
    };
    TextSpec {
        face: node.var("font_face").unwrap_or(&base.face),
        size: node.var("font_size").and_then(|s| s.parse().ok()).unwrap_or(base.size),
        bold: node.var("bold").map_or(base.bold, |b| b == "true"),
        italic: node.var("italic").map_or(base.italic, |i| i == "true"),
        underline: node.var("underline").map_or(base.underline, |u| u == "true"),
        kerning: node.var("kerning").map_or(base.kerning, |k| k == "true"),
        color: node.var("text_color").and_then(hex).or(base.color).unwrap_or(0) & 0xFF_FFFF,
        align,
        field_align,
        rendering,
        etching,
        caret: node.var("caret") == Some("true"),
        wrap: node.var("word_wrap") == Some("true"),
        multiline: node.var("word_wrap") == Some("true") || node.var("multiline") == Some("true"),
        alpha: 1.0,
    }
}

pub fn plain_html(text: &str) -> std::borrow::Cow<'_, str> {
    if !text.contains('<') {
        return text.into();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let Some(end) = rest[start..].find('>') else {
            out.push_str(&rest[start..]);
            return out.into();
        };
        let tag = rest[start + 1..start + end].trim().to_ascii_lowercase();
        if tag == "br" || tag == "br/" || tag == "br /" {
            out.push('\n');
        }
        rest = &rest[start + end + 1..];
    }
    out.push_str(rest);
    out.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_without_style_uses_its_theme_default_with_advanced_antialias() {
        let styles = TextStyles::parse(
            "regular { font-family: Volter; font-size: 9; anti-alias-type: normal; }\nil_regular { font-family: Ubuntu; font-size: 11; etching-color: #b2ffffff; etching-position: bottom; }",
        );
        let node = |kind: &str, style: i32, vars: &[(&str, &str)]| Node {
            kind: kind.into(),
            style,
            vars: vars.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect(),
            ..Node::default()
        };
        let name = node("text", 0, &[("font_face", "Volter Bold"), ("sharpness", "0")]);
        let spec = text_spec(&name, &styles);
        assert_eq!((spec.face, spec.size, spec.rendering.antialias), ("Volter Bold", 9, AntiAlias::Advanced));
        let etched = node("text", 100, &[]);
        assert_eq!(text_spec(&etched, &styles).etching, Some(Etching { argb: 0xB2FF_FFFF, dx: 0, dy: 1 }));
        let label = node("label", 100, &[]);
        assert_eq!(text_spec(&label, &styles).etching.map(|e| e.argb), Some(0xFFFF_FFFF));
    }
}
