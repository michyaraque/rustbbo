use assets::gamedata::Variables;
use proto::messages::MysteryBoxKeys;
use ui::layout::Node;
use ui::window::{Context, Window};

use super::colors::tint;

const FAQ_URL: &str = "mysterybox.faq.url";
const MINIMIZED: &str = "mystery_box_toolbar_extension_minimised";
const MINIMIZED_HEIGHT: i32 = 25;
const TOOL_TIP: &str = "tool_tip_caption";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Minimize,
    Maximize,
    Faq,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Size {
    Full,
    Minimized,
}

struct Item {
    name: &'static str,
    color: &'static str,
    overlay: &'static str,
    small: &'static str,
    region: &'static str,
}

const BOX: Item = Item { name: "box", color: "box_colour", overlay: "box_overlay", small: "small_box", region: "box_region" };
const KEY: Item = Item { name: "key", color: "key_colour", overlay: "key_overlay", small: "small_key", region: "key_region" };

pub struct Tracker {
    pub window: Window,
    size: Size,
    full_height: i32,
}

pub fn faq_url(variables: &Variables) -> Option<String> {
    variables.get(FAQ_URL).filter(|url| !url.is_empty())
}

pub fn classify(path: &[String]) -> Option<Click> {
    path.iter().find_map(|name| match name.as_str() {
        "minimize_region" => Some(Click::Minimize),
        "maximize_region" => Some(Click::Maximize),
        "faq_link" => Some(Click::Faq),
        _ => None,
    })
}

impl Tracker {
    pub fn new(layout: &Node, variables: &Variables) -> Self {
        let mut window = Window::new(layout.clone()).in_context(Context::Widgets);
        window.anchored = true;
        window.show("faq_link", faq_url(variables).is_some());
        let size = if variables.boolean(MINIMIZED) { Size::Minimized } else { Size::Full };
        Self { full_height: window.root.rect.h, window, size }
    }

    pub fn resize(&mut self, click: Click) {
        match click {
            Click::Minimize => self.size = Size::Minimized,
            Click::Maximize => self.size = Size::Full,
            Click::Faq => {}
        }
    }

    pub fn refresh(&mut self, texts: &Variables, keys: &MysteryBoxKeys) {
        let minimized = self.size == Size::Minimized;
        self.window.show("minimize_region", !minimized);
        self.window.show("maximize_region", minimized);
        self.window.root.rect.h = if minimized { MINIMIZED_HEIGHT } else { self.full_height };
        for (item, color) in [(BOX, &keys.box_color), (KEY, &keys.key_color)] {
            self.show_item(&item, color, texts);
        }
    }

    fn show_item(&mut self, item: &Item, color: &str, texts: &Variables) {
        let tint = tint(color);
        for name in [item.color, item.small] {
            if let (Some(node), Some(tint)) = (self.window.node_mut(name), tint) {
                node.color = Some(tint);
            }
        }
        self.window.show(item.color, tint.is_some());
        self.window.show(item.overlay, tint.is_some());
        self.window.show(item.small, tint.is_some() && self.size == Size::Minimized);
        let tool_tip = tint.and_then(|_| texts.get(&format!("mysterybox.tracker.{}.{}", item.name, color.to_lowercase())));
        if let Some(region) = self.window.node_mut(item.region) {
            region.vars.insert(TOOL_TIP.into(), tool_tip.unwrap_or_default().into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tracker(variables: &str) -> Tracker {
        let child = |name: &str| Node { name: name.into(), ..Node::default() };
        let names = [
            "minimize_region",
            "maximize_region",
            "box_colour",
            "box_overlay",
            "small_box",
            "box_region",
            "key_colour",
            "small_key",
            "faq_link",
        ];
        let mut root = Node { children: names.map(child).into(), ..Node::default() };
        root.rect.h = 137;
        Tracker::new(&root, &Variables::parse(variables))
    }

    fn visible(tracker: &Tracker, name: &str) -> bool {
        tracker.window.root.find(name).is_some_and(|node| node.visible)
    }

    #[test]
    fn owned_colours_are_shown_and_shrink_with_the_tracker() {
        let mut tracker = tracker("");
        let keys = MysteryBoxKeys { box_color: "Blue".into(), key_color: String::new() };
        let texts = Variables::parse("mysterybox.tracker.box.blue=Blue box");
        tracker.refresh(&texts, &keys);
        assert!(visible(&tracker, "box_colour") && !visible(&tracker, "key_colour") && !visible(&tracker, "small_box"));
        assert_eq!(tracker.window.root.find("box_region").and_then(|n| n.var(TOOL_TIP)), Some("Blue box"));
        tracker.resize(Click::Minimize);
        tracker.refresh(&texts, &keys);
        assert!(visible(&tracker, "small_box") && !visible(&tracker, "small_key") && visible(&tracker, "maximize_region"));
        assert_eq!(tracker.window.root.rect.h, MINIMIZED_HEIGHT);
        tracker.resize(Click::Maximize);
        tracker.refresh(&texts, &keys);
        assert_eq!(tracker.window.root.rect.h, 137);
    }

    #[test]
    fn the_help_link_needs_an_address() {
        assert!(!visible(&tracker(""), "faq_link"));
        assert!(visible(&tracker("mysterybox.faq.url=https://example.test/help"), "faq_link"));
    }
}
