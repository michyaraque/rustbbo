use render::{DrawList, Quad, TexRect};
use ui::wrap::Spaces;

use crate::engine::text::{Antialias, FontFace, Style, TextCache};
use crate::host::State;
use crate::windows::wrap_lines;

pub const GUTTER: f32 = 2.0;
pub const BODY: u32 = 8_309_486;
pub const WHITE: u32 = 0xff_ffff;
const THICK: Antialias = Antialias::Advanced { sharpness: 0, thickness: 50 };

pub const fn heading(size: u16, color: u32) -> Style {
    Style::new(FontFace::Ubuntu, size, color).with_antialias(THICK)
}

pub fn text(state: &State, key: &str, fallback: &str) -> String {
    let text = state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(key));
    text.unwrap_or_else(|| fallback.to_owned())
}

pub fn field_height(cache: &TextCache, style: Style) -> f32 {
    cache.line_height(style) + 2.0 * GUTTER
}

pub fn field_width(cache: &mut TextCache, style: Style, text: &str) -> f32 {
    (cache.width(style, text) + 2.0 * GUTTER).ceil()
}

pub fn wrapped_height(cache: &mut TextCache, style: Style, text: &str, width: f32) -> f32 {
    wrap_lines(cache, style, text, width - 2.0 * GUTTER, Spaces::Hanging).len() as f32 * cache.line_height(style) + 2.0 * GUTTER
}

pub fn wrapped(cache: &mut TextCache, out: &mut DrawList, style: Style, text: &str, (x, y): (f32, f32), width: f32) {
    let line_height = cache.line_height(style);
    for (row, line) in wrap_lines(cache, style, text, width - 2.0 * GUTTER, Spaces::Hanging).into_iter().enumerate() {
        cache.draw(out, style, x + GUTTER, y + GUTTER + row as f32 * line_height, line);
    }
}

pub fn line(cache: &mut TextCache, out: &mut DrawList, style: Style, text: &str, (x, y): (f32, f32)) {
    cache.draw(out, style, x + GUTTER, y + GUTTER, text);
}

pub fn picture(out: &mut DrawList, tex: Option<TexRect>, (x, y): (f32, f32), alpha: u8) {
    if let Some(tex) = tex {
        out.push(Quad::sprite(tex, x, y, false).tint(WHITE, alpha));
    }
}
