use render::DrawList;

use super::prelude::Art;
use super::view::snap;
use crate::engine::assets::AssetStore;
use crate::engine::text::{FontFace, Style, TextCache};
use crate::windows::slices::Scale9;

const GRID: Scale9 = Scale9 { left: 8, top: 10, width: 6, height: 4 };
pub const HEIGHT: f32 = 40.0;
const PADDING: f32 = 64.0;
const TEXT_SIZE: u16 = 18;
const TEXT: u32 = 0xFFFFFF;
const TEXT_INACTIVE: u32 = 10066329;

fn style(color: u32) -> Style {
    Style::new(FontFace::UbuntuBold, TEXT_SIZE, color)
}

pub fn natural_width(text: &mut TextCache, caption: &str) -> f32 {
    text.width(style(TEXT), caption).ceil() + PADDING
}

#[derive(Default)]
pub struct Button {
    pub active: bool,
    pub x: f32,
    pub w: f32,
    hover: bool,
    pressed: bool,
}

impl Button {
    pub fn enabled(x: f32) -> Self {
        Self { active: true, x, ..Self::default() }
    }

    fn contains(&self, (x, y): (f32, f32), top: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= top && y < top + HEIGHT
    }

    pub fn hover(&mut self, point: (f32, f32), top: f32) {
        self.hover = self.active && self.contains(point, top);
    }

    pub fn press(&mut self, point: (f32, f32), top: f32) {
        if self.active && self.contains(point, top) {
            self.pressed = true;
        }
    }

    pub fn release(&mut self, point: (f32, f32), top: f32) -> bool {
        let fired = self.pressed && self.contains(point, top);
        self.pressed = false;
        fired
    }

    pub fn skin(&self, skins: &[Art; 4]) -> &'static str {
        let state = match (self.active, self.pressed && self.hover, self.hover) {
            (false, _, _) => 3,
            (true, true, _) => 1,
            (true, false, true) => 2,
            (true, false, false) => 0,
        };
        skins[state].key
    }

    pub fn text_colour(&self) -> u32 {
        if self.active { TEXT } else { TEXT_INACTIVE }
    }

    pub fn draw(&self, out: &mut DrawList, (text, assets): (&mut TextCache, &AssetStore), skins: &[Art; 4], (left, top): (f32, f32), caption: &str) {
        let x = left + self.x;
        if let Some(tex) = assets.peek_image(self.skin(skins)) {
            GRID.draw(out, tex, x, top, self.w, HEIGHT);
        }
        let style = style(self.text_colour());
        let (tw, th) = (text.width(style, caption), text.line_height(style));
        text.draw(out, style, snap(x + (self.w - tw) / 2.0), snap(top + (HEIGHT - th) / 2.0), caption);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::client_login_flow::prelude::GREEN;

    #[test]
    fn follows_the_reference_states() {
        let mut b = Button { active: true, x: 0.0, w: 100.0, ..Button::default() };
        assert_eq!(b.skin(&GREEN), GREEN[0].key);
        b.hover((10.0, 10.0), 0.0);
        assert_eq!(b.skin(&GREEN), GREEN[2].key);
        b.press((10.0, 10.0), 0.0);
        assert_eq!(b.skin(&GREEN), GREEN[1].key);
        assert!(b.release((10.0, 10.0), 0.0));
        b.press((10.0, 10.0), 0.0);
        assert!(!b.release((200.0, 10.0), 0.0));
        b.active = false;
        assert_eq!((b.skin(&GREEN), b.text_colour()), (GREEN[3].key, TEXT_INACTIVE));
    }
}
