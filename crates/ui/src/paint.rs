use crate::layout::Node;
use crate::skin::{Descriptions, Piece, Rect, Skin};

const BUTTON_MARGIN: (i32, i32) = (8, 4);

#[derive(Debug, Clone, PartialEq)]
pub enum Command<'a> {
    Image { asset: &'a str, source: Option<Rect>, dest: Rect, tiled: bool, color: Option<u32> },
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

impl<'a, S: Skins> Painter<'a, S> {
    pub fn new(descriptions: &'a Descriptions, skins: &'a S) -> Self {
        Self { descriptions, skins, pieces: Vec::new() }
    }

    pub fn paint(&mut self, node: &'a Node, origin: (i32, i32), out: &mut Vec<Command<'a>>) {
        if !node.visible {
            return;
        }
        let rect = Rect::new(origin.0 + node.rect.x, origin.1 + node.rect.y, node.rect.w, node.rect.h);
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
                if let Some(asset) = node.var("asset_uri") {
                    out.push(Command::Image { asset, source: None, dest: rect, tiled: false, color: None });
                }
            }
            kind => {
                self.skinned(node, kind, rect, out);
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
        for child in &node.children {
            self.paint(child, (rect.x, rect.y), out);
        }
    }

    fn skinned(&mut self, node: &'a Node, kind: &str, rect: Rect, out: &mut Vec<Command<'a>>) {
        {
            {
                if let Some(skin_asset) = self.descriptions.skin_asset(kind, node.style) {
                    match self.skins.skin(skin_asset) {
                        Some(skin) => {
                            self.pieces.clear();
                            skin.layout(node.state, rect, &mut self.pieces);
                            for p in &self.pieces {
                                out.push(Command::Image {
                                    asset: skin.asset_for(node.state),
                                    source: Some(p.source),
                                    dest: p.dest,
                                    tiled: p.tiled,
                                    color: node.color.filter(|_| p.colorize),
                                });
                            }
                        }
                        None => self.skins.request(skin_asset),
                    }
                }
            }
        }
    }
}
