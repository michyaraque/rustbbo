use markup::html::Element;
use plugins::color::Color;
use ui::window::{Context, Window};

use super::elements::{element, named, style};
use super::names::Name;
use crate::host::Ctx;

const HUES: u32 = 12;
const LIGHTS: [u32; 7] = [88, 76, 64, 50, 38, 27, 17];
const GREYS: u32 = HUES;
const SWATCH: i32 = 18;
const SIDE: i32 = 6;
const OWNER: u32 = 0;

fn channel(hue: u32, light: u32, shift: u32) -> u8 {
    let position = (hue * 60 / 2 + shift) % 360;
    let distance = if position > 180 { 360 - position } else { position };
    let level = 120u32.saturating_sub(distance).min(60) * 100 / 60;
    let strength = if light > 50 { 100 - light } else { light } * 85 / 100;
    let value = light + strength * level / 50 - strength;
    (value.min(100) * 255 / 100) as u8
}

pub fn colors() -> Vec<Color> {
    let greys = (0..GREYS).map(|step| {
        let level = (255 - step * 255 / (GREYS - 1)) as u8;
        Color::rgb(level, level, level)
    });
    let hues = LIGHTS.iter().flat_map(|&light| {
        (0..HUES).map(move |hue| Color::rgb(channel(hue, light, 0), channel(hue, light, 240), channel(hue, light, 120)))
    });
    greys.chain(hues).collect()
}

fn swatch(index: usize, color: Color) -> Element {
    let paint = Element::new("div").with("style", format!("width: 16px; height: 16px; background-color: #{:06x}ff", color.number()));
    named(element("ui-region", "swatch"), Name::Option(OWNER, index as u32)).holding([paint])
}

pub fn open(ctx: &mut Ctx, at: ui::skin::Rect) -> Option<Window> {
    let boot = ctx.state.boot.clone()?;
    let swatches: Vec<Element> = colors().into_iter().enumerate().map(|(index, color)| swatch(index, color)).collect();
    let lines = swatches.chunks(HUES as usize).map(|line| element("div", "line").holding(line.iter().cloned()));
    let root = element("ui-border", "palette skin-3").with("theme", "classic").holding(lines);
    let css = format!(
        ".palette {{ padding: {SIDE}px; --color: #ffffff00; }} .line {{ flex-direction: row; }}
         .swatch {{ width: {SWATCH}px; height: {SWATCH}px; padding: 1px; }}"
    );
    let root = ctx.state.views.compose(vec![root, style(&css)], &boot.content.ui, &mut ctx.state.text);
    let root = root.inspect_err(|e| log::warn!("the palette cannot be shown: {e}")).ok()?;
    let (width, height) = (root.rect.w, root.rect.h);
    let desktop = ctx.state.ui.desktop;
    let mut window = Window::new(root).in_context(Context::Popups);
    let below = at.y + at.h;
    let y = if below + height > desktop.1 { at.y - height } else { below };
    window.origin = ((at.x + at.w - width).clamp(0, (desktop.0 - width).max(0)), y.max(0));
    Some(window)
}

pub fn picked(window: &Window, x: i32, y: i32) -> Option<Color> {
    match Name::touched(&window.hit(x, y)?)? {
        Name::Option(OWNER, index) => colors().get(index as usize).copied(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_palette_goes_from_white_to_black_and_has_every_hue() {
        let colors = colors();
        assert_eq!((colors[0], colors[11], colors.len()), (Color::WHITE, Color::BLACK, 96));
        let middle = &colors[12 + 3 * 12..12 + 4 * 12];
        assert!(middle[0].number() >> 16 > 0xC0 && middle[0].number() & 0xFF < 0x40);
        assert!(middle[4].number() >> 8 & 0xFF > 0xC0 && middle[8].number() & 0xFF > 0xC0);
        assert!(middle.windows(2).all(|pair| pair[0] != pair[1]));
    }
}
