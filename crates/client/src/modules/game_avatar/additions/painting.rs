use render::Quad;

use super::Additions;
use crate::content::Bundle;
use crate::engine::assets::AssetStore;
use crate::scene::painter::{Owner, Painter};

pub struct AdditionPainter<'a> {
    pub assets: &'a mut AssetStore,
    pub library: &'a Bundle,
    pub painter: &'a mut Painter,
}

fn snap(value: f64) -> f32 {
    (value + 0.5).floor() as f32
}

impl AdditionPainter<'_> {
    pub fn paint(&mut self, additions: &Additions, at: [f32; 2], depth: f64) {
        for s in additions.sprites() {
            let Some(asset) = s.asset.filter(|_| s.visible && s.alpha > 0.0) else { continue };
            let library = self.library;
            let Some(tex) = self.assets.image(asset, || library.url(asset)) else { continue };
            let alpha = s.alpha.clamp(0.0, 255.0) as u8;
            let quad = Quad::sprite(tex, snap(at[0] as f64 + s.x), snap(at[1] as f64 + s.y), false).tint(0xFFFFFF, alpha);
            if additions.typing.as_ref().is_some_and(|typing| std::ptr::eq(typing, s)) {
                self.painter.push_owned(depth + s.depth, quad, Owner::ScreenOnly);
            } else {
                self.painter.push(depth + s.depth, quad);
            }
        }
    }
}
