use crate::layout::Node;
use crate::param::H_CENTER;
use crate::style::Etching;
use crate::text::{AntiAlias, EtchingPosition, Rendering, TextStyles};
use crate::wrap::Spaces;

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
    pub spaces: Spaces,
    pub multiline: bool,
    pub newlines: bool,
    pub max_chars: usize,
    pub restrict: Option<&'a str>,
    pub max_lines: usize,
    pub filter: Option<crate::edit::TextFilter>,
    pub overflow: Option<&'a str>,
    pub letter_spacing: f32,
    pub leading: f32,
    pub alpha: f32,
}

pub(crate) fn hex(value: &str) -> Option<u32> {
    u32::from_str_radix(value.trim().trim_start_matches("0x"), 16).ok()
}

fn is_text(kind: &str) -> bool {
    matches!(kind, "text" | "input" | "password" | "label" | "formatted_text" | "html" | "link")
}

fn pixels(node: &Node, variable: &str) -> f32 {
    node.var(variable).filter(|_| is_text(&node.kind)).and_then(|value| value.parse().ok()).unwrap_or(0.0)
}

pub fn text_spec<'a>(node: &'a Node, styles: &'a TextStyles) -> TextSpec<'a> {
    let base = node.var("text_style").and_then(|n| styles.get(n)).unwrap_or_else(|| styles.for_element(node.style));
    let centered_label = &*node.kind == "label" && node.params & H_CENTER == H_CENTER;
    let align = if centered_label {
        Align::Center
    } else {
        match node.var("auto_size") {
            Some("center") => Align::Center,
            Some("right") => Align::Right,
            _ => Align::Left,
        }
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
        spaces: if node.var("caret") == Some("true") { Spaces::Kept } else { Spaces::Hanging },
        multiline: node.var("word_wrap") == Some("true") || node.var("multiline") == Some("true"),
        newlines: node.var("multiline") == Some("true"),
        max_chars: node.var("max_chars").and_then(|m| m.parse().ok()).unwrap_or(0),
        restrict: node.var("restrict").filter(|r| !r.is_empty()),
        max_lines: node.var("max_lines").and_then(|m| m.parse().ok()).unwrap_or(0),
        filter: node.var("text_filter").and_then(crate::edit::TextFilter::named),
        overflow: node
            .var("overflow_replace")
            .filter(|mark| !mark.is_empty() && matches!(node.var("auto_size"), None | Some("none" | "right"))),
        letter_spacing: pixels(node, "spacing"),
        leading: pixels(node, "leading"),
        alpha: 1.0,
    }
}

pub fn text_margins(node: &Node) -> [i32; 4] {
    if matches!(&*node.kind, "input" | "password") { [0; 4] } else { node.margins }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HtmlRun {
    pub text: String,
    pub color: Option<u32>,
    pub bold: bool,
    pub line: usize,
}

fn font_color(tag: &str) -> Option<u32> {
    let at = tag.find("color")?;
    let value = tag[at + 5..].trim_start().strip_prefix('=')?.trim_start();
    let value = value.trim_start_matches(['"', '\'']);
    let end = value.find(['"', '\'', ' ']).unwrap_or(value.len());
    u32::from_str_radix(value[..end].trim_start_matches('#'), 16).ok()
}

pub fn html_runs(text: &str) -> Vec<HtmlRun> {
    let mut runs = Vec::new();
    let (mut colors, mut bold, mut line) = (Vec::<u32>::new(), 0usize, 0usize);
    let mut rest = text;
    let push = |runs: &mut Vec<HtmlRun>, s: &str, color: Option<u32>, bold: bool, line: usize| {
        if !s.is_empty() {
            runs.push(HtmlRun { text: s.to_string(), color, bold, line });
        }
    };
    while let Some(start) = rest.find('<') {
        push(&mut runs, &rest[..start], colors.last().copied(), bold > 0, line);
        let Some(end) = rest[start..].find('>') else {
            rest = &rest[start..];
            break;
        };
        let tag = rest[start + 1..start + end].trim().to_ascii_lowercase();
        match tag.as_str() {
            "br" | "br/" | "br /" => line += 1,
            "b" => bold += 1,
            "/b" => bold = bold.saturating_sub(1),
            "/font" => {
                colors.pop();
            }
            t if t.starts_with("font") => colors.push(font_color(t).unwrap_or_else(|| colors.last().copied().unwrap_or(u32::MAX))),
            _ => {}
        }
        rest = &rest[start + end + 1..];
    }
    push(&mut runs, rest, colors.last().copied(), bold > 0, line);
    for r in &mut runs {
        if r.color == Some(u32::MAX) {
            r.color = None;
        }
    }
    runs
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
    fn html_runs_carry_font_colors_bold_and_lines() {
        let runs = html_runs("Usage: <font color=\"#BD7800\">3/10</font><br><b>x</b>");
        assert_eq!(runs.len(), 3);
        assert_eq!((runs[0].text.as_str(), runs[0].color), ("Usage: ", None));
        assert_eq!((runs[1].text.as_str(), runs[1].color, runs[1].line), ("3/10", Some(0xBD7800), 0));
        assert_eq!((runs[2].text.as_str(), runs[2].bold, runs[2].line), ("x", true, 1));
    }

    #[test]
    fn resize_alignment_does_not_change_text_alignment() {
        let styles = TextStyles::default();
        let mut node = Node { kind: "text".into(), params: crate::param::ALIGN_CENTER, ..Node::default() };
        node.vars.insert("auto_size".into(), "left".into());
        assert_eq!(text_spec(&node, &styles).align, Align::Left);
        node.vars.insert("auto_size".into(), "center".into());
        assert_eq!(text_spec(&node, &styles).align, Align::Center);
    }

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
        let spaced = [("spacing", "-0.6"), ("leading", "2")];
        let distances = |kind: &str| {
            let node = node(kind, 100, &spaced);
            let spec = text_spec(&node, &styles);
            (spec.letter_spacing, spec.leading)
        };
        assert_eq!(distances("text"), (-0.6, 2.0));
        assert_eq!(distances("itemlist_vertical"), (0.0, 0.0));
        let label = node("label", 100, &[]);
        assert_eq!(text_spec(&label, &styles).etching.map(|e| e.argb), Some(0xFFFF_FFFF));
    }
}
