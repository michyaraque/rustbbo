mod texts;

use render::{DrawList, TexRect};

use self::texts::Texts;
use super::view::{CARD_WIDTH, SCREEN_MARGIN, snap};
use crate::engine::text::{FontFace, Style, TextCache};
use crate::modules::client_login::deeplink::Interception;
use crate::windows::shapes::{self, Area};

const FILL: u32 = 0x00813E;
const FILL_HOVER: u32 = 0x009A4B;
const FILL_PRESSED: u32 = 0x006B33;
const EDGE: u32 = 0x8EDA55;
const TEXT: u32 = 0xFFFFFF;
const CHOSEN_FILL: u32 = 0x061421;
const CHOSEN_ALPHA: u8 = 214;
const CHOSEN_TEXT: u32 = 0xC9D9E6;
const SHADOW_ALPHA: u8 = 70;
const SHADOW_DROP: f32 = 2.0;
const RADIUS: u16 = 4;
const BORDER: f32 = 1.0;
const HEIGHT: f32 = 44.0;
const GAP: f32 = 16.0;
pub const ROOM: f32 = GAP + HEIGHT + SCREEN_MARGIN;
const STYLE: Style = Style::new(FontFace::Ubuntu, 18, TEXT);
const TICK_GAP: f32 = 10.0;
const TICK_HEIGHT: f32 = 11.0;
const TICK_THICKNESS: f32 = 3.0;
const TICK_COLUMNS: [f32; 11] = [4.0, 5.0, 6.0, 7.0, 8.0, 7.0, 6.0, 5.0, 4.0, 3.0, 2.0];

#[derive(Default)]
pub struct DefaultClientButton {
    area: Area,
    hover: bool,
    pressed: bool,
}

fn caption(texts: &Texts, state: Interception, hover: bool) -> &'static str {
    match (state, hover) {
        (Interception::Off, _) => texts.choose,
        (Interception::On, false) => texts.chosen,
        (Interception::On, true) => texts.leave,
    }
}

impl DefaultClientButton {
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

    pub fn draw(
        &mut self,
        out: &mut DrawList,
        (text, white): (&mut TextCache, TexRect),
        (width, height): (f32, f32),
        card_bottom: f32,
        environment: &str,
        state: Interception,
    ) {
        if !text.is_ready(FontFace::Ubuntu) {
            return;
        }
        let texts = texts::of(environment);
        let tick = TICK_COLUMNS.len() as f32 + TICK_GAP;
        let w = CARD_WIDTH.min(width - SCREEN_MARGIN * 2.0);
        let top = (card_bottom + GAP).min(height - SCREEN_MARGIN - HEIGHT);
        self.area = (snap((width - w) / 2.0), snap(top), w, HEIGHT);
        let (x, y, w, h) = self.area;
        let (fill, alpha, color) = match (state, self.pressed && self.hover, self.hover) {
            (Interception::On, _, _) => (CHOSEN_FILL, CHOSEN_ALPHA, if self.hover { TEXT } else { CHOSEN_TEXT }),
            (Interception::Off, true, _) => (FILL_PRESSED, u8::MAX, TEXT),
            (Interception::Off, false, true) => (FILL_HOVER, u8::MAX, TEXT),
            (Interception::Off, false, false) => (FILL, u8::MAX, TEXT),
        };
        match state {
            Interception::Off => {
                shapes::rounded(out, white, (x, y + SHADOW_DROP, w, h), RADIUS, 0, SHADOW_ALPHA);
                shapes::rounded(out, white, (x, y, w, h), RADIUS, EDGE, u8::MAX);
                shapes::rounded(out, white, (x + BORDER, y + BORDER, w - BORDER * 2.0, h - BORDER * 2.0), RADIUS - 1, fill, alpha);
            }
            Interception::On => shapes::rounded(out, white, (x, y, w, h), RADIUS, fill, alpha),
        }
        let shown = caption(texts, state, self.hover);
        let (shown_w, shown_h) = (text.width(STYLE, shown), text.line_height(STYLE));
        let shows_tick = state == Interception::On && !self.hover;
        let start = snap(x + (w - shown_w - if shows_tick { tick } else { 0.0 }) / 2.0);
        if shows_tick {
            let top = snap(y + (h - TICK_HEIGHT) / 2.0);
            for (column, drop) in (0u8..).zip(TICK_COLUMNS) {
                shapes::rect(out, white, (start + f32::from(column), top + drop - 2.0, 1.0, TICK_THICKNESS), EDGE, u8::MAX);
            }
        }
        let left = if shows_tick { start + tick } else { start };
        text.draw(out, Style { color, ..STYLE }, left, snap(y + (h - shown_h) / 2.0), shown);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_answers_only_to_a_press_and_a_release_inside() {
        let mut button = DefaultClientButton { area: (100.0, 10.0, 80.0, 30.0), ..DefaultClientButton::default() };
        button.press((110.0, 20.0));
        assert!(button.release((120.0, 25.0)));
        assert!(!button.release((120.0, 25.0)));
        button.press((110.0, 20.0));
        assert!(!button.release((20.0, 25.0)));
        button.press((20.0, 20.0));
        assert!(!button.release((120.0, 25.0)));
    }

    #[test]
    fn it_says_what_it_does_or_that_it_is_done() {
        let texts = texts::of("es");
        assert_eq!(caption(texts, Interception::Off, true), "Usar como cliente predeterminado");
        assert_eq!(caption(texts, Interception::On, false), "Es tu cliente predeterminado");
        assert_eq!(caption(texts, Interception::On, true), "Dejar de usarlo");
    }
}
