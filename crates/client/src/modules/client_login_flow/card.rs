use render::{DrawList, TexRect};

use crate::windows::shapes::{self, Area};

const RADIUS: u16 = 8;
const FILL: u32 = 0x061421;
const FILL_ALPHA: u8 = 214;
const SHADOW: u32 = 0x000000;
const SHADOW_ALPHA: u8 = 70;
const SHADOW_DROP: f32 = 4.0;
const EDGE: u32 = 0xFFFFFF;
const EDGE_ALPHA: u8 = 28;

pub fn draw(out: &mut DrawList, white: TexRect, (x, y, w, h): Area) {
    shapes::rounded(out, white, (x, y + SHADOW_DROP, w, h), RADIUS, SHADOW, SHADOW_ALPHA);
    shapes::rounded(out, white, (x, y, w, h), RADIUS, FILL, FILL_ALPHA);
    let r = f32::from(RADIUS);
    shapes::rect(out, white, (x + r, y, w - r * 2.0, 1.0), EDGE, EDGE_ALPHA);
}
