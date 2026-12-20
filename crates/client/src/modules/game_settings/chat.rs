use proto::messages::{BubbleWidth, ChatMode, ChatPreferences, ScrollSpeed};
use ui::layout::Node;
use ui::window::Window;

use super::config::Config;
use crate::windows::dropdown::{self, Menus};

pub const MODE: &str = "chat_mode";
pub const BUBBLE_WIDTH: &str = "chat_bubble_width";
pub const SCROLL_SPEED: &str = "chat_scroll_speed";

const TEXTS: [(&str, &str, &str); 5] = [
    ("settings_title", "toolbar.chat.settings.title", "Chat settings"),
    ("chat_settings_info", "toolbar.chat.settings.info", "Choose how chat appears for you."),
    ("chat_mode_label", "toolbar.chat.settings.mode", "Chat mode"),
    ("chat_bubble_width_label", "toolbar.chat.settings.bubble_width", "Bubble width"),
    ("chat_scroll_speed_label", "toolbar.chat.settings.scroll_speed", "Scroll speed"),
];

const MODES: [(&str, &str); 2] =
    [("navigator.roomsettings.chat.mode.free.flow", "Free flow"), ("navigator.roomsettings.chat.mode.line.by.line", "Line by line")];

const WIDTHS: [(&str, &str); 3] = [
    ("navigator.roomsettings.chat.bubbles.width.wide", "Wide"),
    ("navigator.roomsettings.chat.bubbles.width.normal", "Normal"),
    ("navigator.roomsettings.chat.bubbles.width.thin", "Thin"),
];

const SPEEDS: [(&str, &str); 3] = [
    ("navigator.roomsettings.chat.speed.fast", "Fast"),
    ("navigator.roomsettings.chat.speed.normal", "Normal"),
    ("navigator.roomsettings.chat.speed.slow", "Slow"),
];

pub struct ChatView {
    pub window: Window,
}

impl Menus for ChatView {
    const MENUS: &'static [&'static str] = &[MODE, BUBBLE_WIDTH, SCROLL_SPEED];

    fn window(&self) -> &Window {
        &self.window
    }

    fn window_mut(&mut self) -> &mut Window {
        &mut self.window
    }
}

impl ChatView {
    pub fn new(template: &Node, config: &Config, current: ChatPreferences) -> Self {
        let mut window = Window::new(template.clone());
        for (name, key, fallback) in TEXTS {
            window.caption(name, config.text(key, fallback));
        }
        let mut view = Self { window };
        for (menu, items, selection) in [
            (MODE, &MODES[..], current.mode.wire()),
            (BUBBLE_WIDTH, &WIDTHS[..], current.bubble_width.wire()),
            (SCROLL_SPEED, &SPEEDS[..], current.scroll_speed.wire()),
        ] {
            let items = items.iter().map(|&(key, fallback)| config.text(key, fallback)).collect();
            dropdown::populate(&mut view.window, menu, items, selection);
        }
        view.window.arrange();
        view
    }

    pub fn preferences(&self) -> ChatPreferences {
        let pick = |menu: &str, default: i32| self.selection(menu).map_or(default, |i| i as i32);
        ChatPreferences {
            mode: ChatMode::from_wire(pick(MODE, ChatMode::FreeFlow.wire())),
            bubble_width: BubbleWidth::from_wire(pick(BUBBLE_WIDTH, BubbleWidth::Normal.wire())),
            scroll_speed: ScrollSpeed::from_wire(pick(SCROLL_SPEED, ScrollSpeed::Normal.wire())),
        }
    }
}

pub fn update(current: &mut ChatPreferences, wanted: ChatPreferences) -> bool {
    if *current == wanted {
        return false;
    }
    *current = wanted;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::skin::Rect;

    fn menu(name: &str) -> Node {
        Node { kind: "dropmenu".into(), name: name.into(), rect: Rect::new(0, 0, 237, 24), params: 177, ..Node::default() }
    }

    #[test]
    fn selections_map_to_the_room_chat_settings_values() {
        let root = Node { kind: "border".into(), children: vec![menu(MODE), menu(BUBBLE_WIDTH), menu(SCROLL_SPEED)], ..Node::default() };
        let (texts, variables) = Default::default();
        let config = Config::new(&texts, &variables);
        let current = ChatPreferences { mode: ChatMode::LineByLine, bubble_width: BubbleWidth::Thin, scroll_speed: ScrollSpeed::Fast };
        let mut view = ChatView::new(&root, &config, current);
        assert_eq!(view.preferences(), current);
        assert_eq!(view.window.root.find(BUBBLE_WIDTH).unwrap().items, ["Wide", "Normal", "Thin"]);
        assert!(view.select(BUBBLE_WIDTH, 0));
        let mut stored = current;
        assert!(update(&mut stored, view.preferences()));
        assert_eq!(stored.bubble_width, BubbleWidth::Wide);
        assert!(!update(&mut stored, view.preferences()));
    }
}
