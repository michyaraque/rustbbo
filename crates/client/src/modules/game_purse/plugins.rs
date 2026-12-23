use ui::layout::{Node, TOOL_TIP_CAPTION};
use ui::skin::Rect;

use super::SETTINGS_BUTTON;
use crate::additions::PLUGINS_BUTTON_ICON;

pub const BUTTON: &str = "plugins_button";
const PLACE: &str = "plugins_and_settings";
const PICTURE: &str = "asset_uri";
const GREEN: u32 = 0x4D965A;
const GAP: i32 = 2;
const ICON: (i32, i32) = (12, 11);

fn picture(button: &mut Node) -> Option<&mut Node> {
    button.children.iter_mut().find(|child| child.vars.contains_key(PICTURE))
}

/// Halves the settings button and leaves the left half to one that opens the plugins.
pub fn share_place(node: &mut Node, title: &str) -> bool {
    let Some(at) = node.children.iter().position(|child| &*child.name == SETTINGS_BUTTON) else {
        return node.children.iter_mut().any(|child| share_place(child, title));
    };
    let mut settings = node.children.remove(at);
    let place = settings.rect;
    let width = (place.w - GAP) / 2;
    let gear = picture(&mut settings).map(|gear| gear.rect);
    settings.resize(width, place.h);
    settings.rect = Rect { x: place.w - width, y: 0, w: width, h: place.h };
    let mut plugins = settings.clone();
    if let (Some(node), Some(rect)) = (picture(&mut settings), gear) {
        node.rect = Rect { x: rect.x - (place.w - width) / 2, ..rect };
    }
    (plugins.name, plugins.rect.x) = (BUTTON.into(), 0);
    plugins.vars.insert(TOOL_TIP_CAPTION.into(), title.into());
    plugins.colorize(GREEN);
    if let Some(icon) = picture(&mut plugins) {
        icon.vars.insert(PICTURE.into(), PLUGINS_BUTTON_ICON.into());
        icon.rect = Rect { x: (width - ICON.0) / 2, y: (place.h - ICON.1) / 2, w: ICON.0, h: ICON.1 };
    }
    let shared = Node { name: PLACE.into(), rect: place, children: vec![plugins, settings], ..Node::default() };
    node.children.insert(at, shared);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plugins_take_the_left_half_of_the_settings() {
        let picture = |x| Node {
            rect: Rect { x, y: 1, w: 61, h: 18 },
            vars: [(PICTURE.into(), "gear".into())].into_iter().collect(),
            ..Node::default()
        };
        let place = Rect { x: 0, y: 42, w: 50, h: 19 };
        let settings = Node { name: SETTINGS_BUTTON.into(), rect: place, children: vec![picture(-5)], ..Node::default() };
        let list = Node { children: vec![Node::default(), settings], ..Node::default() };
        let mut root = Node { children: vec![list], ..Node::default() };
        assert!(share_place(&mut root, "Plugins"));

        let shared = root.find(PLACE).unwrap();
        assert_eq!(shared.rect, place);
        let halves: Vec<_> = shared.children.iter().map(|half| (&*half.name, half.rect.x, half.rect.w)).collect();
        assert_eq!(halves, [(BUTTON, 0, 24), (SETTINGS_BUTTON, 26, 24)]);
        let pictures: Vec<_> = shared.children.iter().map(|half| (half.children[0].var(PICTURE), half.children[0].rect.x)).collect();
        assert_eq!(pictures, [(Some(PLUGINS_BUTTON_ICON), 6), (Some("gear"), -18)]);
        assert_eq!(shared.children[0].var(TOOL_TIP_CAPTION), Some("Plugins"));
    }

    #[test]
    fn a_purse_without_settings_stays_as_it_is() {
        assert!(!share_place(&mut Node { children: vec![Node::default()], ..Node::default() }, "Plugins"));
    }
}
