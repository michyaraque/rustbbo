use crate::bitmap::BitmapFit;
use crate::layout::Node;
use crate::param::{FORCE_CLIPPING, PARENT_CONTEXT};
use crate::property::DISPLAY_AS_PASSWORD;

const TEXT_BACKGROUND: u32 = 0xFFFFFF;
const SHAPE_COLOR: u32 = 0xFFFF_FFFF;
const PASSWORD_MASK: char = '*';
use crate::skin::{Descriptions, Piece, Rect, Skin, State};
use crate::spec::hex;
pub use crate::spec::{Align, HtmlRun, TextSpec, html_runs, plain_html, text_margins, text_spec};
use crate::style::{DynamicStyle, Effect, Etching, Role};
use crate::tag;
use crate::text::{EtchingPosition, TextStyles};

const DEFAULT_BITMAP_ETCHING: (i32, i32) = (0, -1);

#[derive(Debug, Default)]
pub struct Theme {
    pub descriptions: Descriptions,
    pub text: TextStyles,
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
        around: Option<Rect>,
        effect: Effect,
    },
    Fill {
        rect: Rect,
        color: u32,
        effect: Effect,
    },
    Skeleton {
        rect: Rect,
        line: i32,
    },
    Clip(Option<Rect>),
    Html {
        rect: Rect,
        html: &'a str,
        spec: TextSpec<'a>,
    },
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
    spans: Vec<crate::shape::Span>,
    clip: Option<Rect>,
    skeletons: bool,
}

#[derive(Clone, Copy, Default)]
struct Inherited {
    clip: Option<Rect>,
    around: Option<Rect>,
    forced: Option<Rect>,
    viewport: Option<Rect>,
    effect: Effect,
    style: Option<(DynamicStyle, State)>,
    loading: bool,
}

const OPEN_EXTENT: i32 = i32::MAX / 4;
const SKELETON_LEADING: i32 = 4;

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
        Self { theme, skins, pieces: Vec::new(), spans: Vec::new(), clip: None, skeletons: false }
    }

    pub fn with_skeletons(mut self, on: bool) -> Self {
        self.skeletons = on;
        self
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
        let loading = self.skeletons && (inherited.loading || node.is_loading()) && !node.kind.starts_with("button");
        let unblended = effect;
        let effect = effect.fade(node.blend);
        let rect = Rect::new(origin.0 + node.rect.x + effect.dx, origin.1 + node.rect.y + effect.dy, node.rect.w, node.rect.h);
        let own_context = node.params & PARENT_CONTEXT == 0;
        if own_context && inherited.viewport.is_some_and(|view| view.intersect(rect).is_empty()) {
            return;
        }
        let viewport = if crate::arrange::viewport(node) { Some(rect) } else { inherited.viewport.filter(|_| !own_context) };
        let local = Effect { dx: 0, dy: 0, ..effect };
        let sized_by_text = matches!(&*node.kind, "text" | "label" | "input" | "password" | "formatted_text" | "html" | "link");
        let outer = match (own_context, node.params & FORCE_CLIPPING != 0) {
            (false, _) if node.has_tag(tag::POINTER) => inherited.around,
            (false, _) => inherited.clip,
            (true, true) => inherited.forced,
            (true, false) => None,
        };
        let fixed_field = sized_by_text && &*node.kind != "label" && node.var("auto_size").is_none_or(|a| a == "none");
        let sized_by_picture = node.image().is_some() && node.var("fit_size_to_contents") == Some("true");
        let grows = sized_by_text || sized_by_picture;
        let clip = if ((own_context || node.clipping) && !grows) || fixed_field { narrow(outer, rect) } else { outer };
        let forced = match (own_context, node.clipping) {
            (true, true) => Some(Rect::new(rect.x, rect.y, OPEN_EXTENT, OPEN_EXTENT)),
            (true, false) => None,
            (false, true) => narrow(inherited.forced, rect),
            (false, false) => inherited.forced,
        };
        let culled = clip.is_some_and(|c| {
            let visible = c.intersect(rect);
            visible.w == 0 || visible.h == 0
        });
        if !culled && (out.is_empty() || self.clip != clip) {
            self.clip = clip;
            out.push(Command::Clip(clip));
        }
        match &*node.kind {
            _ if culled => {}
            "text" | "label" | "formatted_text" | "html" | "link" if loading => {
                let spec = text_spec(node, &self.theme.text);
                let [left, top, right, bottom] = text_margins(node);
                let inner = Rect::new(rect.x + left, rect.y + top, rect.w - left - right, rect.h - top - bottom);
                out.push(Command::Skeleton { rect: inner, line: spec.size as i32 + SKELETON_LEADING });
            }
            "static_bitmap" | "bitmap" | "bitmap_fill" | "display_object_wrapper" if loading => {
                out.push(Command::Skeleton { rect, line: 0 })
            }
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
                    let [left, top, right, bottom] = text_margins(node);
                    let inner = Rect::new(rect.x + left, rect.y + top, rect.w - left - right, rect.h - top - bottom);
                    let rich = matches!(&*node.kind, "formatted_text" | "html") && node.caption.contains("<font");
                    if rich {
                        out.push(Command::Html { rect: inner, html: &node.caption, spec });
                    } else {
                        let text = if matches!(&*node.kind, "formatted_text" | "html") {
                            plain_html(&node.caption)
                        } else if node.var(DISPLAY_AS_PASSWORD) == Some("true") {
                            PASSWORD_MASK.to_string().repeat(node.caption.chars().count()).into()
                        } else {
                            node.caption.as_str().into()
                        };
                        out.push(Command::Text { rect: inner, text, spec });
                    }
                }
            }
            "static_bitmap" | "bitmap" | "bitmap_fill" | "display_object_wrapper" => {
                let local = Effect { etching: local.etching.or_else(|| bitmap_etching(node)), ..local };
                match node.image() {
                    Some("") => {}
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
                    None if !node.name.is_empty() && !culled => {
                        out.push(Command::Bitmap { name: &node.name, dest: rect, around: outer, effect: local })
                    }
                    None => {}
                }
            }
            kind @ ("shape" | "gradient") => {
                self.spans.clear();
                if kind == "shape" {
                    let color =
                        node.color.or_else(|| self.theme.descriptions.get(kind, node.style).and_then(|d| d.color)).unwrap_or(SHAPE_COLOR);
                    crate::shape::shape(node, rect, color, &mut self.spans);
                } else {
                    crate::shape::gradient(node, rect, &mut self.spans);
                }
                for span in &self.spans {
                    out.push(Command::Fill { rect: span.rect, color: span.color, effect: local.fade(span.alpha) });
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
                "text"
                    | "input"
                    | "label"
                    | "formatted_text"
                    | "link"
                    | "static_bitmap"
                    | "bitmap"
                    | "bitmap_fill"
                    | "display_object_wrapper"
            );
        let inherited_effect = if skin_only { Effect { dx: 0, dy: 0, ..unblended } } else { local };
        let passed = Inherited { clip, around: outer, forced, viewport, effect: Effect { etching: None, ..inherited_effect }, style, loading };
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

    struct NoSkins;
    impl Skins for NoSkins {
        fn skin(&self, _: &str) -> Option<&Skin> {
            None
        }
        fn request(&self, _: &str) {}
    }

    #[test]
    fn html_tags_become_plain_text() {
        assert_eq!(plain_html("<b>3 items</b> for <b>\"x\"</b>!<br>next"), "3 items for \"x\"!\nnext");
        assert_eq!(plain_html("a < b"), "a < b");
    }

    #[test]
    fn own_context_children_scrolled_out_of_a_list_are_not_drawn() {
        let bar =
            |y: i32| Node { kind: "container".into(), rect: Rect::new(0, y, 10, 5), background: true, color: Some(1), ..Node::default() };
        let list = Node {
            kind: "itemlist".into(),
            rect: Rect::new(0, 0, 10, 20),
            params: PARENT_CONTEXT,
            tags: vec![tag::ITEMLIST.into()],
            children: vec![bar(0), bar(17), bar(20)],
            ..Node::default()
        };
        let theme = Theme::default();
        let mut out = Vec::new();
        Painter::new(&theme, &NoSkins).paint(&list, (0, 0), &mut out);
        let drawn: Vec<i32> = out.iter().filter_map(|c| if let Command::Fill { rect, .. } = c { Some(rect.y) } else { None }).collect();
        assert_eq!(drawn, [0, 17]);
    }

    #[test]
    fn texts_and_labels_are_drawn_with_the_blend_of_their_node() {
        let text = |kind: &str, blend: f32| Node {
            kind: kind.into(),
            caption: "Hi".into(),
            rect: Rect::new(0, 0, 40, 20),
            params: PARENT_CONTEXT,
            blend,
            ..Node::default()
        };
        let own = Node { rect: Rect::new(0, 0, 40, 20), blend: 0.5, children: vec![text("text", 0.5)], ..Node::default() };
        let root = Node { rect: Rect::new(0, 0, 40, 20), children: vec![text("text", 0.6), text("label", 0.25), own], ..Node::default() };
        let theme = Theme::default();
        let mut out = Vec::new();
        Painter::new(&theme, &NoSkins).paint(&root, (0, 0), &mut out);
        let alphas: Vec<f32> =
            out.iter().filter_map(|c| if let Command::Text { spec, .. } = c { Some(spec.alpha) } else { None }).collect();
        assert_eq!(alphas, [0.6, 0.25, 0.25]);
    }

    #[test]
    fn a_picture_that_sizes_its_node_is_only_cut_by_what_is_around_it() {
        let picture = |fits: &str| {
            let mut node =
                Node { kind: "static_bitmap".into(), rect: Rect::new(10, 60, 40, 30), params: PARENT_CONTEXT, ..Node::default() };
            node.set_image("hotel");
            node.vars.insert("fit_size_to_contents".into(), fits.into());
            node
        };
        let clip_of = |fits: &str| {
            let root = Node { rect: Rect::new(0, 0, 100, 90), children: vec![picture(fits)], ..Node::default() };
            let mut out = Vec::new();
            let theme = Theme::default();
            Painter::new(&theme, &NoSkins).paint(&root, (0, 0), &mut out);
            out.iter().rev().find_map(|command| if let Command::Clip(clip) = command { *clip } else { None })
        };
        assert_eq!(clip_of("true"), Some(Rect::new(0, 0, 100, 90)));
        assert_eq!(clip_of("false"), Some(Rect::new(10, 60, 40, 30)));
    }

    #[test]
    fn the_pointer_of_a_bubble_is_not_cut_by_its_edge() {
        let clip_of = |tags: Vec<Box<str>>| {
            let pointer = Node { rect: Rect::new(20, 40, 16, 12), params: PARENT_CONTEXT, tags, ..Node::default() };
            let bubble = Node { rect: Rect::new(0, 0, 60, 50), children: vec![pointer], ..Node::default() };
            let mut out = Vec::new();
            let theme = Theme::default();
            Painter::new(&theme, &NoSkins).paint(&bubble, (0, 0), &mut out);
            out.iter().rev().find_map(|command| if let Command::Clip(clip) = command { *clip } else { None })
        };
        assert_eq!(clip_of(vec![]), Some(Rect::new(20, 40, 16, 10)));
        assert_eq!(clip_of(vec![tag::POINTER.into()]), Some(Rect::new(20, 40, 16, 12)));
    }

    #[test]
    fn own_context_children_escape_ancestor_clipping() {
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
        assert_eq!(clips.len(), 3);
        assert_eq!(clips[2], (Rect::new(8, -12, 10, 10), Some(Rect::new(8, -12, 10, 10))));
    }
}
