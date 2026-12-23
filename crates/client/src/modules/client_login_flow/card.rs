use render::{DrawList, TexRect};

use super::default_client;
use super::view::{SCREEN_MARGIN, snap};
use crate::windows::shapes::{self, Area};

const RADIUS: u16 = 8;
const FILL: u32 = 0x061421;
const FILL_ALPHA: u8 = 214;
const SHADOW: u32 = 0x000000;
const SHADOW_ALPHA: u8 = 70;
const SHADOW_DROP: f32 = 4.0;
const EDGE: u32 = 0xFFFFFF;
const EDGE_ALPHA: u8 = 28;

pub fn top(screen_height: f32, height: f32) -> f32 {
    let centred = (screen_height - height) / 2.0;
    let above_the_button = screen_height - height - default_client::ROOM;
    snap(centred.min(above_the_button).max(SCREEN_MARGIN))
}

pub fn draw(out: &mut DrawList, white: TexRect, (x, y, w, h): Area) {
    shapes::rounded(out, white, (x, y + SHADOW_DROP, w, h), RADIUS, SHADOW, SHADOW_ALPHA);
    shapes::rounded(out, white, (x, y, w, h), RADIUS, FILL, FILL_ALPHA);
    let r = f32::from(RADIUS);
    shapes::rect(out, white, (x + r, y, w - r * 2.0, 1.0), EDGE, EDGE_ALPHA);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_is_in_the_middle_unless_the_button_under_it_would_not_fit() {
        assert_eq!(top(720.0, 322.0), 199.0);
        assert_eq!(top(420.0, 322.0), 98.0 - default_client::ROOM);
        assert_eq!(top(300.0, 322.0), SCREEN_MARGIN);
    }
}
