use std::hash::{Hash, Hasher};

use ahash::AHasher;
use render::{ComposeKind, DrawList, Quad, TexRect};

use crate::content::UiContent;
use crate::engine::assets::AssetStore;
use crate::engine::compose::{Compositions, ImageKey};
use crate::engine::pick::Target;
use crate::engine::text::{self, Antialias, FontFace, Style, TextCache};
use crate::scene::painter::{Owner, Painter};
use crate::wired::cinematic::Cinematic;

pub const BUBBLE_ASSET: &str = "pet_experience_bubble_png";
const VISIBLE_MS: f64 = 1000.0;
const OFFSET: [f32; 2] = [-20.0, -80.0];
const FIELD: [f32; 4] = [15.0, 19.0, 30.0, 12.0];
const FIELD_COLOR: u32 = 12_629_248;
const TEXT_COLOR: u32 = 16_777_215;
const FONT_SIZE: u16 = 9;
const GUTTER: f32 = 2.0;
const STYLE: Style = Style::new(FontFace::Volter, FONT_SIZE, TEXT_COLOR).with_antialias(Antialias::Normal);

pub fn alpha(elapsed_ms: f64) -> Option<u8> {
    if !(0.0..VISIBLE_MS).contains(&elapsed_ms) {
        return None;
    }
    Some(((elapsed_ms / VISIBLE_MS * std::f64::consts::PI).sin() * 255.0).trunc() as u8)
}

pub struct Bubble<'a> {
    pub painter: &'a mut Painter,
    pub text: &'a mut TextCache,
    pub assets: &'a mut AssetStore,
    pub compositions: &'a mut Compositions,
    pub ui: &'a UiContent,
    pub white: TexRect,
    pub scratch: &'a mut DrawList,
}

impl Bubble<'_> {
    pub fn paint(&mut self, index: i32, gained: i32, alpha: u8, at: [f32; 2], depth: f64) {
        if alpha == 0 {
            return;
        }
        let ui = self.ui;
        let Some(image) = self.assets.image(BUBBLE_ASSET, || ui.url(BUBBLE_ASSET)) else { return };
        self.scratch.clear();
        self.scratch.push(Quad::sprite(image, 0.0, 0.0, false));
        self.scratch.push(Quad::sprite(self.white, FIELD[0], FIELD[1], false).scaled(FIELD[2], FIELD[3]).tint(FIELD_COLOR, 255));
        self.text.draw(self.scratch, STYLE, FIELD[0] + GUTTER, FIELD[1] + GUTTER, &format!("+{gained}"));
        if self.scratch.quads.iter().any(|q| q.tex.page == text::PENDING_PAGE) {
            return;
        }
        let mut h = AHasher::default();
        (BUBBLE_ASSET, index).hash(&mut h);
        let size = (u32::from(image.w), u32::from(image.h));
        let tex = self.compositions.request_image(ImageKey(h.finish()), size, ComposeKind::Image, &self.scratch.quads);
        let quad = Quad::sprite(tex, at[0] + OFFSET[0], at[1] + OFFSET[1], false).tint(0xFF_FFFF, alpha);
        self.painter.push(depth, quad);
    }
}

pub fn paint_all(
    units: &mut super::Units,
    view: &crate::modules::game_room::RoomView,
    center: [f32; 2],
    cinematic: &Cinematic,
    time_ms: f64,
    bubble: &mut Bubble,
) {
    for u in units.map.values_mut() {
        let Some(pet) = u.pet.as_mut().filter(|p| p.object.experience_timestamp > 0.0) else { continue };
        let Some(alpha) = alpha(time_ms - pet.object.experience_timestamp) else {
            pet.object.experience_timestamp = 0.0;
            continue;
        };
        let Some((sx, sy, depth)) = view.screen(u.motion.position()) else { continue };
        bubble.painter.set_light(cinematic.light(Target::Unit(u.info.index), [sx, sy]));
        bubble.painter.set_owner(Some(Owner::Object(Target::Unit(u.info.index))));
        bubble.paint(u.info.index, pet.object.gained_experience, alpha, [sx as f32 + center[0], sy as f32 + center[1]], depth);
    }
    bubble.painter.set_light(0);
    bubble.painter.set_owner(None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bubble_fades_in_and_out_over_a_second() {
        assert_eq!(alpha(0.0), Some(0));
        assert_eq!(alpha(500.0), Some(255));
        assert_eq!(alpha(250.0), Some(180));
        assert_eq!(alpha(1000.0), None);
        assert_eq!(alpha(-1.0), None);
    }
}
