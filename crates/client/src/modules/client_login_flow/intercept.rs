use render::{DrawList, TexRect};

use crate::engine::text::{FontFace, Style, TextCache};
use crate::modules::client_login::deeplink::Interception;
use crate::windows::shapes;

const CAPTION: &str = "Intercept deeplink";
const STYLE: Style = Style::new(FontFace::Ubuntu, 16, 0xC9D9E6);
const HOVER: u32 = 0xFFFFFF;
const BOX: f32 = 18.0;
const BORDER: f32 = 2.0;
const GAP: f32 = 8.0;
const MARGIN: f32 = 16.0;
const PADDING: f32 = 6.0;
const FILL: u32 = 0x061421;
const FILL_ALPHA: u8 = 214;
const TICK: u32 = 8309486;
const TICK_THICKNESS: f32 = 3.0;
const TICK_COLUMNS: [f32; 8] = [8.0, 9.0, 10.0, 9.0, 8.0, 7.0, 6.0, 5.0];
const TICK_LEFT: f32 = 5.0;

#[derive(Default)]
pub struct InterceptBox {
    area: shapes::Area,
    hover: bool,
    pressed: bool,
}

impl InterceptBox {
    fn contains(&self, (px, py): (f32, f32)) -> bool {
        let (x, y, w, h) = self.area;
        (x..x + w).contains(&px) && (y..y + h).contains(&py)
    }

    pub fn hover(&mut self, point: (f32, f32)) {
        self.hover = self.contains(point);
    }

    pub fn press(&mut self, point: (f32, f32)) {
        self.pressed = self.contains(point);
    }

    pub fn release(&mut self, point: (f32, f32)) -> bool {
        std::mem::take(&mut self.pressed) && self.contains(point)
    }

    pub fn draw(&mut self, out: &mut DrawList, text: &mut TextCache, white: TexRect, width: f32, state: Interception) {
        if !text.is_ready(FontFace::Ubuntu) {
            return;
        }
        let (caption_w, caption_h) = (text.width(STYLE, CAPTION).ceil(), text.line_height(STYLE));
        let w = PADDING * 2.0 + BOX + GAP + caption_w;
        self.area = ((width - MARGIN - w).max(0.0), MARGIN, w, PADDING * 2.0 + BOX);
        let color = if self.hover { HOVER } else { STYLE.color };
        let (x, y) = (self.area.0 + PADDING, self.area.1 + PADDING);
        shapes::rect(out, white, (x, y, BOX, BOX), FILL, FILL_ALPHA);
        shapes::outline(out, white, (x, y, BOX, BOX), BORDER, color, u8::MAX);
        if state == Interception::On {
            for (column, top) in (0u8..).zip(TICK_COLUMNS) {
                shapes::rect(out, white, (x + TICK_LEFT + f32::from(column), y + top, 1.0, TICK_THICKNESS), TICK, u8::MAX);
            }
        }
        text.draw(out, Style { color, ..STYLE }, x + BOX + GAP, y + ((BOX - caption_h) / 2.0).round(), CAPTION);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_answers_only_to_a_press_and_a_release_inside() {
        let mut intercept = InterceptBox { area: (100.0, 10.0, 80.0, 30.0), ..InterceptBox::default() };
        intercept.press((110.0, 20.0));
        assert!(intercept.release((120.0, 25.0)));
        assert!(!intercept.release((120.0, 25.0)));
        intercept.press((110.0, 20.0));
        assert!(!intercept.release((20.0, 25.0)));
        intercept.press((20.0, 20.0));
        assert!(!intercept.release((120.0, 25.0)));
    }
}
