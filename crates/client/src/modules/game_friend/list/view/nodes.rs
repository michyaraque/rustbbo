use ui::layout::Node;
use ui::skin::State;

use super::Measure;

pub(super) const HEADER_ARROW_DOWN: i32 = 12;
pub(super) const HEADER_ARROW_RIGHT: i32 = 15;
pub(super) const CATEGORY_ARROW_DOWN: i32 = 6;
pub(super) const CATEGORY_ARROW_RIGHT: i32 = 9;

pub(super) fn hide_children(node: &mut Node) {
    for c in &mut node.children {
        c.visible = false;
    }
}

pub(super) fn show<'a>(node: &'a mut Node, name: &str, visible: bool) -> Option<&'a mut Node> {
    let child = node.find_mut(name)?;
    child.visible = visible;
    visible.then_some(child)
}

pub fn prepare_bitmap(node: &mut Node, asset: &str) {
    let target = if matches!(&*node.kind, "bitmap" | "static_bitmap") { Some(node) } else { node.find_tag_mut("bitmap") };
    let Some(bitmap) = target else { return };
    bitmap.vars.insert("asset_uri".into(), format!("{asset}_png").into());
    bitmap.vars.insert("fit_size_to_contents".into(), "true".into());
}

pub(super) fn refresh_button(node: &mut Node, name: &str, visible: bool) {
    if let Some(button) = show(node, name, visible) {
        prepare_bitmap(button, name);
    }
}

pub(super) fn set_text_color(node: &mut Node, color: u32) {
    node.vars.insert("text_color".into(), format!("0x{color:06x}").into());
}

pub(super) fn lowest_point(node: &Node) -> i32 {
    node.children.iter().filter(|c| c.visible).map(|c| c.rect.y + c.rect.h).max().unwrap_or(0)
}

pub(super) fn place_arrow(node: &mut Node, caption: &str, arrow: &str, offset: i32, measure: &mut impl Measure) {
    let width = node.find(caption).map_or(0, |c| measure.text_width(c));
    if let Some(a) = node.find_mut(arrow).filter(|a| a.visible) {
        a.rect.x = width + offset;
    }
}

pub(super) fn set_eye(row: &mut Node, over: bool) {
    if let Some(off) = row.find_mut("icon_eye_off") {
        off.visible = !over;
    }
    if let Some(on) = row.find_mut("icon_eye_over") {
        on.visible = over;
    }
}

pub fn hover_eye(root: &mut Node, row: &str, over: bool) {
    if let Some(r) = root.find_mut(row) {
        set_eye(r, over);
    }
}

pub(super) fn set_enabled(node: &mut Node, name: &str, enabled: bool) {
    if let Some(n) = node.find_mut(name) {
        n.state = if enabled { State::Default } else { State::Disabled };
    }
}
