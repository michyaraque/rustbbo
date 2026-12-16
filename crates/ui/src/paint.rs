use crate::layout::Node;
use crate::skin::{Descriptions, Piece, Rect, Skin, State};
use crate::style::{DynamicStyle, Effect, Etching, Role};
use crate::text::{TextStyle, TextStyles};

const BUTTON_MARGIN: (i32, i32) = (8, 4);
const PARENT_CONTEXT: u32 = 16;
const POINTER: (i32, i32) = (13, 9);
const ALIGN_RIGHT: u32 = 1 << 18;
const ALIGN_CENTER: u32 = 1 << 19 | 1 << 18;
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
    pub etching: Option<Etching>,
}

fn hex(value: &str) -> Option<u32> {
    u32::from_str_radix(value.trim().trim_start_matches("0x"), 16).ok()
}

fn etching_offset(position: &str) -> Option<(i32, i32)> {
    Some(match position {
        "top_left" | "top-left" => (-1, -1),
        "top" => (0, -1),
        "top_right" | "top-right" => (1, -1),
        "left" => (-1, 0),
        "right" => (1, 0),
        "bottom_left" | "bottom-left" => (-1, 1),
        "bottom" => (0, 1),
        "bottom_right" | "bottom-right" => (1, 1),
        _ => return None,
    })
}

fn text_spec<'a>(node: &'a Node, styles: &'a TextStyles) -> TextSpec<'a> {
    static PLAIN: std::sync::LazyLock<TextStyle> = std::sync::LazyLock::new(TextStyle::default);
    let base = node.var("text_style").and_then(|n| styles.get(n)).unwrap_or(&PLAIN);
    let align = match (node.var("auto_size"), node.params & ALIGN_CENTER) {
        (Some("center"), _) | (_, ALIGN_CENTER) => Align::Center,
        (Some("right"), _) | (_, ALIGN_RIGHT) => Align::Right,
        _ => Align::Left,
    };
    let etching = node.var("etching_color").and_then(hex).filter(|c| c >> 24 != 0).and_then(|argb| {
        let (dx, dy) = etching_offset(node.var("etching_position")?)?;
        Some(Etching { argb, dx, dy })
    });
    TextSpec {
        face: node.var("font_face").unwrap_or(&base.face),
        size: node.var("font_size").and_then(|s| s.parse().ok()).unwrap_or(base.size),
        bold: node.var("bold").map_or(base.bold, |b| b == "true"),
        underline: node.var("underline").map_or(base.underline, |u| u == "true"),
        color: node.var("text_color").and_then(hex).or(base.color).unwrap_or(0) & 0xFF_FFFF,
        align,
        etching,
    }
}

fn bitmap_etching(node: &Node) -> Option<Etching> {
    let argb = node.var("etching_color").and_then(hex).filter(|c| c >> 24 != 0)?;
    let (dx, dy) = node.var("etching_position").and_then(etching_offset).unwrap_or(DEFAULT_BITMAP_ETCHING);
    Some(Etching { argb, dx, dy })
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command<'a> {
    Image {
        asset: &'a str,
        source: Option<Rect>,
        dest: Rect,
        tiled: bool,
        mirrored: bool,
        centered: bool,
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
        text: &'a str,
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
    effect: Effect,
    style: Option<(DynamicStyle, State)>,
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
        let effect = effect.fade(node.blend);
        let rect = Rect::new(origin.0 + node.rect.x + effect.dx, origin.1 + node.rect.y + effect.dy, node.rect.w, node.rect.h);
        let local = Effect { dx: 0, dy: 0, ..effect };
        let sized_by_text = matches!(&*node.kind, "text" | "label" | "input");
        let clip = if node.clipping && !sized_by_text { Some(inherited.clip.map_or(rect, |c| c.intersect(rect))) } else { inherited.clip };
        if out.is_empty() || self.clip != clip {
            self.clip = clip;
            out.push(Command::Clip(clip));
        }
        match &*node.kind {
            "text" | "input" | "label" => {
                if !node.caption.is_empty() {
                    out.push(Command::Text { rect, text: &node.caption, spec: text_spec(node, &self.theme.text) });
                }
            }
            "static_bitmap" | "bitmap" => {
                let mirrored = node.var("zoom_x") == Some("-1");
                let centered = node.var("pivot_point") == Some("center");
                let local = Effect { etching: local.etching.or_else(|| bitmap_etching(node)), ..local };
                match node.var("asset_uri") {
                    Some(asset) => out.push(Command::Image {
                        asset,
                        source: None,
                        dest: rect,
                        tiled: false,
                        mirrored,
                        centered,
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
                if kind == "bubble" {
                    let pointer = Rect::new(rect.x + (rect.w - POINTER.0) / 2, rect.y + rect.h - POINTER.1, POINTER.0, POINTER.1);
                    self.skinned(node, "bubble_pointer_down", pointer, local, out);
                }
                if kind == "button" && !node.caption.is_empty() {
                    out.push(Command::Text {
                        rect: Rect::new(
                            rect.x + BUTTON_MARGIN.0,
                            rect.y + BUTTON_MARGIN.1,
                            rect.w - 2 * BUTTON_MARGIN.0,
                            rect.h - 2 * BUTTON_MARGIN.1,
                        ),
                        text: &node.caption,
                        spec: TextSpec {
                            face: "Volter",
                            size: 9,
                            bold: false,
                            underline: false,
                            color: if node.style == 1 { 0xFFFFFF } else { 0x000000 },
                            align: Align::Center,
                            etching: None,
                        },
                    });
                }
            }
        }
        let passed = Inherited { clip, effect: Effect { etching: None, ..local }, style };
        for child in &node.children {
            if child.params & PARENT_CONTEXT != 0 {
                self.paint_node(child, (rect.x, rect.y), passed, out, layers);
            } else {
                layers.push((child, (rect.x, rect.y), passed));
            }
        }
    }

    fn skinned(&mut self, node: &'a Node, kind: &str, rect: Rect, effect: Effect, out: &mut Vec<Command<'a>>) {
        let Some(description) = self.theme.descriptions.get(kind, node.style) else { return };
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
                mirrored: false,
                centered: false,
                color: node.color.filter(|_| p.colorize),
                effect: Effect { etching: None, ..effect },
            });
        }
    }
}
