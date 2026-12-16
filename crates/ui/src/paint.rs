use crate::layout::Node;
use crate::skin::{Descriptions, Piece, Rect, Skin, State};
use crate::style::{DynamicStyle, Effect, Role};

const BUTTON_MARGIN: (i32, i32) = (8, 4);
const PARENT_CONTEXT: u32 = 16;

#[derive(Debug, Clone, PartialEq)]
pub enum Command<'a> {
    Image { asset: &'a str, source: Option<Rect>, dest: Rect, tiled: bool, mirrored: bool, color: Option<u32>, effect: Effect },
    Bitmap { name: &'a str, dest: Rect, effect: Effect },
    Text { rect: Rect, text: &'a str, face: &'a str, size: u16, color: u32, bold: bool, centered: bool },
}

pub trait Skins {
    fn skin(&self, asset: &str) -> Option<&Skin>;
    fn request(&self, asset: &str);
}

pub struct Painter<'a, S: Skins> {
    pub descriptions: &'a Descriptions,
    pub skins: &'a S,
    pieces: Vec<Piece>,
}

#[derive(Clone, Copy, Default)]
struct Inherited {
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
    pub fn new(descriptions: &'a Descriptions, skins: &'a S) -> Self {
        Self { descriptions, skins, pieces: Vec::new() }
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
        match &*node.kind {
            "text" | "input" => {
                if !node.caption.is_empty() {
                    out.push(Command::Text {
                        rect,
                        text: &node.caption,
                        face: node.var("font_face").unwrap_or("Ubuntu"),
                        size: node.var("font_size").and_then(|s| s.parse().ok()).unwrap_or(11),
                        color: node.var("text_color").and_then(|c| u32::from_str_radix(c.trim_start_matches("0x"), 16).ok()).unwrap_or(0),
                        bold: node.var("bold") == Some("true"),
                        centered: false,
                    });
                }
            }
            "static_bitmap" | "bitmap" => {
                let mirrored = node.var("zoom_x") == Some("-1");
                match node.var("asset_uri") {
                    Some(asset) => out.push(Command::Image { asset, source: None, dest: rect, tiled: false, mirrored, color: None, effect: local }),
                    None if !node.name.is_empty() => out.push(Command::Bitmap { name: &node.name, dest: rect, effect: local }),
                    None => {}
                }
            }
            kind => {
                self.skinned(node, kind, rect, local, out);
                if kind == "button" && !node.caption.is_empty() {
                    out.push(Command::Text {
                        rect: Rect::new(
                            rect.x + BUTTON_MARGIN.0,
                            rect.y + BUTTON_MARGIN.1,
                            rect.w - 2 * BUTTON_MARGIN.0,
                            rect.h - 2 * BUTTON_MARGIN.1,
                        ),
                        text: &node.caption,
                        face: "Volter",
                        size: 9,
                        color: if node.style == 1 { 0xFFFFFF } else { 0x000000 },
                        bold: false,
                        centered: true,
                    });
                }
            }
        }
        let passed = Inherited { effect: Effect { etching: None, ..local }, style };
        for child in &node.children {
            if child.params & PARENT_CONTEXT != 0 {
                self.paint_node(child, (rect.x, rect.y), passed, out, layers);
            } else {
                layers.push((child, (rect.x, rect.y), passed));
            }
        }
    }

    fn skinned(&mut self, node: &'a Node, kind: &str, rect: Rect, effect: Effect, out: &mut Vec<Command<'a>>) {
        let Some(skin_asset) = self.descriptions.skin_asset(kind, node.style) else { return };
        let Some(skin) = self.skins.skin(skin_asset) else {
            self.skins.request(skin_asset);
            return;
        };
        self.pieces.clear();
        skin.layout(node.state, rect, &mut self.pieces);
        for p in &self.pieces {
            out.push(Command::Image {
                asset: skin.asset_for(node.state),
                source: Some(p.source),
                dest: p.dest,
                tiled: p.tiled,
                mirrored: false,
                color: node.color.filter(|_| p.colorize),
                effect: Effect { etching: None, ..effect },
            });
        }
    }
}
