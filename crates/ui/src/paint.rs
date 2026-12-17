use crate::bitmap::BitmapFit;
use crate::layout::Node;
use crate::param::{ALIGN_CENTER, ALIGN_RIGHT, FORCE_CLIPPING, H_CENTER, PARENT_CONTEXT};

const TEXT_BACKGROUND: u32 = 0xFFFFFF;
const PASSWORD_MASK: char = '*';
use crate::skin::{Descriptions, Piece, Rect, Skin, State};
use crate::style::{DynamicStyle, Effect, Etching, Role};
use crate::text::{AntiAlias, EtchingPosition, Rendering, TextStyles};

const DEFAULT_BITMAP_ETCHING: (i32, i32) = (0, -1);

#[derive(Debug, Default)]
pub struct Theme {
    pub descriptions: Descriptions,
    pub text: TextStyles,
}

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
    pub underline: bool,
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

fn hex(value: &str) -> Option<u32> {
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
        underline: node.var("underline").map_or(base.underline, |u| u == "true"),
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

fn bitmap_etching(node: &Node) -> Option<Etching> {
    let argb = node.var("etching_color").and_then(hex).filter(|c| c >> 24 != 0)?;
    let (dx, dy) = node.var("etching_position").and_then(EtchingPosition::parse).map_or(DEFAULT_BITMAP_ETCHING, |p| (p.dx, p.dy));
    Some(Etching { argb, dx, dy })
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command<'a> {
    Image {
        asset: &'a str,
        source: Option<Rect>,
        dest: Rect,
        tiled: bool,
        fit: Option<BitmapFit>,
        greyscale: bool,
        color: Option<u32>,
        effect: Effect,
    },
    Bitmap {
        name: &'a str,
        dest: Rect,
        effect: Effect,
    },
    Fill {
        rect: Rect,
        color: u32,
        effect: Effect,
    },
    Clip(Option<Rect>),
    Text {
        rect: Rect,
        text: std::borrow::Cow<'a, str>,
        spec: TextSpec<'a>,
    },
}

pub trait Skins {
    fn skin(&self, asset: &str) -> Option<&Skin>;
    fn request(&self, asset: &str);
}

pub struct Painter<'a, S: Skins> {
    pub theme: &'a Theme,
    pub skins: &'a S,
    pieces: Vec<Piece>,
    clip: Option<Rect>,
}

#[derive(Clone, Copy, Default)]
struct Inherited {
    clip: Option<Rect>,
    forced: Option<Rect>,
    effect: Effect,
    style: Option<(DynamicStyle, State)>,
}

const OPEN_EXTENT: i32 = i32::MAX / 4;

fn narrow(clip: Option<Rect>, rect: Rect) -> Option<Rect> {
    Some(clip.map_or(rect, |c| c.intersect(rect)))
}

fn role(node: &Node) -> Option<Role> {
    if node.has_tag("#icon") {
        Some(Role::Icon)
    } else if node.has_tag("#bg") {
        Some(Role::Background)
    } else {
        None
    }
}

impl<'a, S: Skins> Painter<'a, S> {
    pub fn new(theme: &'a Theme, skins: &'a S) -> Self {
        Self { theme, skins, pieces: Vec::new(), clip: None }
    }

    pub fn paint(&mut self, node: &'a Node, origin: (i32, i32), out: &mut Vec<Command<'a>>) {
        self.surface(node, origin, Inherited::default(), out);
    }

    fn surface(&mut self, node: &'a Node, origin: (i32, i32), inherited: Inherited, out: &mut Vec<Command<'a>>) {
        let mut layers = Vec::new();
        self.paint_node(node, origin, inherited, out, &mut layers);
        for (child, origin, inherited) in layers {
            self.surface(child, origin, inherited, out);
        }
    }

    fn paint_node(
        &mut self,
        node: &'a Node,
        origin: (i32, i32),
        inherited: Inherited,
        out: &mut Vec<Command<'a>>,
        layers: &mut Vec<(&'a Node, (i32, i32), Inherited)>,
    ) {
        if !node.visible {
            return;
        }
        let mut effect = inherited.effect;
        let mut style = inherited.style;
        if let Some(own) = node.dynamic {
            effect = effect.then(Effect::of(own, Role::Owner, node.state));
            style = Some((own, node.state));
        }
        if let (Some((s, state)), Some(r)) = (style, role(node)) {
            effect = effect.then(Effect::of(s, r, state));
        }
        let unblended = effect;
        let effect = effect.fade(node.blend);
        let rect = Rect::new(origin.0 + node.rect.x + effect.dx, origin.1 + node.rect.y + effect.dy, node.rect.w, node.rect.h);
        let local = Effect { dx: 0, dy: 0, ..effect };
        let sized_by_text = matches!(&*node.kind, "text" | "label" | "input" | "password" | "formatted_text" | "html" | "link");
        let bounded = sized_by_text && node.width_limits.1 > 0;
        let own_context = node.params & PARENT_CONTEXT == 0;
        let outer = match (own_context, node.params & FORCE_CLIPPING != 0) {
            (false, _) => inherited.clip,
            (true, true) => inherited.forced,
            (true, false) => None,
        };
        let clip = if ((own_context || node.clipping) && !sized_by_text) || bounded { narrow(outer, rect) } else { outer };
        let forced = match (own_context, node.clipping) {
            (true, true) => Some(Rect::new(rect.x, rect.y, OPEN_EXTENT, OPEN_EXTENT)),
            (true, false) => None,
            (false, true) => narrow(inherited.forced, rect),
            (false, false) => inherited.forced,
        };
        if out.is_empty() || self.clip != clip {
            self.clip = clip;
            out.push(Command::Clip(clip));
        }
        match &*node.kind {
            "text" | "input" | "password" | "label" | "formatted_text" | "html" | "link" => {
                if node.background {
                    out.push(Command::Fill { rect, color: node.color.unwrap_or(TEXT_BACKGROUND) & 0xFF_FFFF, effect: local });
                }
                if node.var("border") == Some("true") {
                    let color = node.var("border_color").and_then(hex).unwrap_or(0) & 0xFF_FFFF;
                    for edge in [
                        Rect::new(rect.x, rect.y, rect.w, 1),
                        Rect::new(rect.x, rect.y + rect.h - 1, rect.w, 1),
                        Rect::new(rect.x, rect.y + 1, 1, rect.h - 2),
                        Rect::new(rect.x + rect.w - 1, rect.y + 1, 1, rect.h - 2),
                    ] {
                        out.push(Command::Fill { rect: edge, color, effect: local });
                    }
                }
                let spec = TextSpec { alpha: effect.mul[3], ..text_spec(node, &self.theme.text) };
                if !node.caption.is_empty() || spec.caret {
                    let [left, top, right, bottom] = node.margins;
                    let inner = Rect::new(rect.x + left, rect.y + top, rect.w - left - right, rect.h - top - bottom);
                    let text = if matches!(&*node.kind, "formatted_text" | "html") {
                        plain_html(&node.caption)
                    } else if node.var("display_as_password") == Some("true") {
                        PASSWORD_MASK.to_string().repeat(node.caption.chars().count()).into()
                    } else {
                        node.caption.as_str().into()
                    };
                    out.push(Command::Text { rect: inner, text, spec });
                }
            }
            "static_bitmap" | "bitmap" | "display_object_wrapper" => {
                let local = Effect { etching: local.etching.or_else(|| bitmap_etching(node)), ..local };
                match node.var("asset_uri") {
                    Some(asset) => out.push(Command::Image {
                        asset,
                        source: None,
                        dest: rect,
                        tiled: false,
                        fit: Some(BitmapFit::from_node(node)),
                        greyscale: node.var("greyscale") == Some("true"),
                        color: node.color,
                        effect: local,
                    }),
                    None if !node.name.is_empty() => out.push(Command::Bitmap { name: &node.name, dest: rect, effect: local }),
                    None => {}
                }
            }
            kind => {
                if node.background
                    && node.alpha > 0
                    && let Some(color) = node.color
                {
                    out.push(Command::Fill { rect, color, effect: local.fade(node.alpha as f32 / 255.0) });
                }
                self.skinned(node, kind, rect, local, out);
            }
        }
        let skin_only = node.params & PARENT_CONTEXT != 0
            && !matches!(
                &*node.kind,
                "text" | "input" | "label" | "formatted_text" | "link" | "static_bitmap" | "bitmap" | "display_object_wrapper"
            );
        let inherited_effect = if skin_only { Effect { dx: 0, dy: 0, ..unblended } } else { local };
        let passed = Inherited { clip, forced, effect: Effect { etching: None, ..inherited_effect }, style };
        for child in &node.children {
            if child.params & PARENT_CONTEXT != 0 {
                self.paint_node(child, (rect.x, rect.y), passed, out, layers);
            } else {
                layers.push((child, (rect.x, rect.y), passed));
            }
        }
    }

    fn skinned(&mut self, node: &'a Node, kind: &str, rect: Rect, effect: Effect, out: &mut Vec<Command<'a>>) {
        let Some(description) = self.theme.descriptions.get(kind, node.style).filter(|d| !d.asset.is_empty()) else { return };
        let Some(skin) = self.skins.skin(&description.asset) else {
            self.skins.request(&description.asset);
            return;
        };
        self.pieces.clear();
        skin.layout(Some(description), node.state, rect, &mut self.pieces);
        for p in &self.pieces {
            out.push(Command::Image {
                asset: skin.asset_for(Some(description), node.state),
                source: Some(p.source),
                dest: p.dest,
                tiled: p.tiled,
                fit: None,
                greyscale: false,
                color: node.color.or(description.color).filter(|_| p.colorize && !node.background),
                effect: Effect { etching: None, ..effect },
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_tags_become_plain_text() {
        assert_eq!(plain_html("<b>3 items</b> for <b>\"x\"</b>!<br>next"), "3 items for \"x\"!\nnext");
        assert_eq!(plain_html("a < b"), "a < b");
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
        let label = node("label", 100, &[]);
        assert_eq!(text_spec(&label, &styles).etching.map(|e| e.argb), Some(0xFFFF_FFFF));
    }

    #[test]
    fn own_context_children_escape_ancestor_clipping() {
        struct NoSkins;
        impl Skins for NoSkins {
            fn skin(&self, _: &str) -> Option<&Skin> {
                None
            }
            fn request(&self, _: &str) {}
        }
        let fill = |name: &str, rect: Rect, params: u32| Node {
            name: name.into(),
            kind: "container".into(),
            rect,
            params,
            background: true,
            color: Some(0xFFFFFF),
            ..Node::default()
        };
        let mut content = fill("content", Rect::new(8, 8, 50, 50), PARENT_CONTEXT);
        content.children = vec![fill("inner", Rect::new(0, -20, 10, 10), PARENT_CONTEXT), fill("own", Rect::new(0, -20, 10, 10), 0)];
        let mut root = fill("root", Rect::new(0, 0, 66, 66), 0);
        root.children = vec![content];
        let theme = Theme::default();
        let mut out = Vec::new();
        Painter::new(&theme, &NoSkins).paint(&root, (0, 0), &mut out);
        let mut clip = None;
        let mut clips = Vec::new();
        for c in &out {
            match c {
                Command::Clip(c) => clip = *c,
                Command::Fill { rect, .. } => clips.push((*rect, clip)),
                _ => {}
            }
        }
        assert_eq!(clips[2], (Rect::new(8, -12, 10, 10), Some(Rect::new(8, 8, 10, 0))));
        assert_eq!(clips[3], (Rect::new(8, -12, 10, 10), Some(Rect::new(8, -12, 10, 10))));
    }
}
