use render::{DrawList, Quad};
use ui::layout::Node;
use ui::skin::Rect;
use ui::window::Window;
use ui::{scrollbar, target};

use super::fields::{TextSpot, coloured_at};
use crate::content::UiContent;
use crate::engine::text::TextCache;

const COPYABLE: &str = "copyable";
const LIGHT_ALPHA: u8 = 48;

pub fn let_copy(node: &mut Node) {
    node.vars.insert(COPYABLE.into(), "true".into());
}

fn found(ui: &UiContent, cache: &mut TextCache, window: &Window, point: (i32, i32)) -> Option<TextSpot> {
    let path = target::under(&window.root, window.origin, point)?;
    let node = scrollbar::at_path(&window.root, &path);
    if node.var(COPYABLE) != Some("true") {
        return None;
    }
    let corner =
        (0..=path.len()).map(|n| scrollbar::at_path(&window.root, &path[..n]).rect).fold(window.origin, |at, r| (at.0 + r.x, at.1 + r.y));
    coloured_at(ui, cache, node, Rect::new(corner.0, corner.1, node.rect.w, node.rect.h), point)
}

pub fn copied_at(ui: &UiContent, cache: &mut TextCache, window: &Window, point: (i32, i32)) -> Option<String> {
    found(ui, cache, window, point).map(|spot| spot.text)
}

pub fn light(ui: &UiContent, cache: &mut TextCache, window: &Window, point: (i32, i32), out: &mut DrawList) -> bool {
    let Some(spot) = found(ui, cache, window, point) else { return false };
    let light = Quad::sprite(cache.white, spot.rect.x as f32, spot.rect.y as f32, false);
    out.push(light.scaled(spot.rect.w as f32, spot.rect.h as f32).tint(spot.color, LIGHT_ALPHA));
    true
}
