use render::{DrawList, Quad};
use ui::layout::Node;
use ui::paint::{Command, Painter, Skins};
use ui::skin::{Descriptions, Rect, Skin};

use crate::content::UiContent;
use crate::engine::assets::AssetStore;
use crate::engine::text::{FontFace, Style, TextCache};

struct StoreSkins<'a> {
    assets: &'a AssetStore,
    missing: std::cell::RefCell<Vec<String>>,
}

impl Skins for StoreSkins<'_> {
    fn skin(&self, asset: &str) -> Option<&Skin> {
        self.assets.skin(asset)
    }

    fn request(&self, asset: &str) {
        self.missing.borrow_mut().push(asset.to_string());
    }
}

pub struct WindowPainter<'a> {
    pub ui: &'a UiContent,
    pub assets: &'a mut AssetStore,
    pub text: &'a mut TextCache,
    pub out: &'a mut DrawList,
}

fn face(name: &str, bold: bool) -> FontFace {
    match (name.to_ascii_lowercase().as_str(), bold) {
        ("volter", false) => FontFace::Volter,
        ("volter", true) => FontFace::VolterBold,
        (_, true) => FontFace::UbuntuBold,
        _ => FontFace::Ubuntu,
    }
}

impl WindowPainter<'_> {
    pub fn window(&mut self, window: &ui::window::Window, rects: &mut Vec<Rect>) {
        if window.visible {
            rects.push(window.bounds());
            self.paint(&window.root, window.origin, &self.ui.descriptions);
        }
    }

    pub fn paint(&mut self, root: &Node, origin: (i32, i32), descriptions: &Descriptions) {
        let mut wanted_images = Vec::new();
        let missing_skins = {
            let skins = StoreSkins { assets: self.assets, missing: Default::default() };
            let mut commands = Vec::new();
            Painter::new(descriptions, &skins).paint(root, origin, &mut commands);
            for c in commands {
                match c {
                    Command::Image { asset, source, dest, tiled, color } => {
                        let Some(sheet) = self.assets.peek_image(asset) else {
                            wanted_images.push(asset.to_string());
                            continue;
                        };
                        let tex = match source {
                            Some(r) => sheet.sub(r.x as u16, r.y as u16, r.w as u16, r.h as u16),
                            None => Some(sheet),
                        };
                        let Some(tex) = tex else { continue };
                        let quad = match source {
                            None => Quad::sprite(
                                tex,
                                (dest.x + (dest.w - tex.w as i32) / 2) as f32,
                                (dest.y + (dest.h - tex.h as i32) / 2) as f32,
                                false,
                            ),
                            Some(_) => {
                                let mut q = Quad::sprite(tex, dest.x as f32, dest.y as f32, false).scaled(dest.w as f32, dest.h as f32);
                                if tiled {
                                    q.repeat = [dest.w as f32 / tex.w.max(1) as f32, dest.h as f32 / tex.h.max(1) as f32];
                                }
                                q
                            }
                        };
                        self.out.push(quad.tint(color.unwrap_or(0xFFFFFF), 255));
                    }
                    Command::Text { rect, text, face: name, size, color, bold } => {
                        let style = Style::new(face(name, bold), size, color);
                        let y = rect.y as f32 + ((rect.h as f32 - self.text.line_height(style)) / 2.0).max(0.0);
                        self.text.draw(self.out, style, rect.x as f32, y.round(), text);
                    }
                }
            }
            skins.missing.into_inner()
        };
        let ui = self.ui;
        for asset in wanted_images {
            self.assets.request_image(&asset, || ui.url(&asset));
        }
        for asset in missing_skins {
            self.assets.request_skin(&asset, || ui.url(&asset));
        }
    }
}
