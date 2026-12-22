use render::DrawList;
use ui::desktop::Pointer;
use ui::skin::Rect;

use super::Target;
use super::art::{GREEN, GREEN_OVER, GREEN_PRESSED};
use super::ink::WHITE;
use super::pad::{Pad, Touch};
use crate::engine::assets::AssetStore;
use crate::engine::text::{FontFace, Style, TextCache};
use crate::windows::slices::Scale9;

pub const HEIGHT: f32 = 40.0;
const PADDING: f32 = 64.0;
const GRID: Scale9 = Scale9 { left: 8, top: 10, width: 6, height: 4 };
const STYLE: Style = Style::new(FontFace::UbuntuBold, 18, WHITE);

pub struct GreenButton {
    caption: String,
}

impl GreenButton {
    pub fn new(caption: String) -> Self {
        Self { caption }
    }

    pub fn width(&self, cache: &mut TextCache) -> f32 {
        (cache.width(STYLE, &self.caption) + PADDING).round()
    }

    pub fn draw(
        &self,
        out: &mut DrawList,
        cache: &mut TextCache,
        assets: &AssetStore,
        (x, y): (f32, f32),
        (target, pad): (Target, &mut Pad<Target>),
    ) {
        let width = self.width(cache);
        pad.place(Rect::new(x as i32, y as i32, width as i32, HEIGHT as i32), target, Pointer::Hand);
        let picture = match pad.touch(target) {
            Touch::Idle => GREEN,
            Touch::Over => GREEN_OVER,
            Touch::Pressed => GREEN_PRESSED,
        };
        if let Some(tex) = picture.texture(assets) {
            GRID.draw(out, tex, x, y, width, HEIGHT);
        }
        let left = x + (width - cache.width(STYLE, &self.caption)) / 2.0;
        let top = y + (HEIGHT - cache.line_height(STYLE)) / 2.0;
        cache.draw(out, STYLE, left, top, &self.caption);
    }
}
