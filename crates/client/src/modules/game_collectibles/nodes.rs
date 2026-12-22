use ui::layout::Node;
use ui::skin::State;

pub fn caption(root: &mut Node, name: &str, text: impl Into<String>) {
    if let Some(node) = root.find_mut(name) {
        node.caption = text.into();
    }
}

pub fn show(root: &mut Node, name: &str, visible: bool) {
    if let Some(node) = root.find_mut(name) {
        node.visible = visible;
    }
}

pub fn enable(root: &mut Node, name: &str, enabled: bool) {
    if let Some(node) = root.find_mut(name) {
        node.state = if enabled { State::Default } else { State::Disabled };
    }
}

pub fn colorize(root: &mut Node, name: &str, color: u32) {
    if let Some(node) = root.find_mut(name) {
        node.colorize(color);
    }
}

pub fn set_width(root: &mut Node, name: &str, width: i32) {
    if let Some(node) = root.find_mut(name) {
        node.rect.w = width;
    }
}

pub fn width(root: &Node, name: &str) -> i32 {
    root.find(name).map_or(0, |node| node.rect.w)
}
