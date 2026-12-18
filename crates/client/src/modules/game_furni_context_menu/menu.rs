use ui::layout::Node;
use ui::skin::State;
use ui::window::{Context, Window};

use crate::context_anchor::Anchor;
use crate::context_fade::ContextFade;

pub const MENU_OFFSET: i32 = 4;
const BUTTON_DEFAULT: u32 = 0x2D2A27;
const BUTTON_HOVER: u32 = 0x48A4CD;
const BUTTONS: &str = "buttons";
const MINIMIZE: &str = "minimize";
const USE: &str = "use";
pub const NAME_KEY: &str = "furni.generic_usable.name";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Use,
    Minimize,
    Maximize,
    Other,
}

pub struct UsableMenu {
    pub furni_id: i32,
    pub window: Window,
    pub minimized: Window,
    pub anchor: Anchor,
    pub fade: ContextFade,
    pub mouse_over: bool,
}

impl UsableMenu {
    pub fn new(template: &Node, minimized: &Node, furni_id: i32, name: Option<String>, now_ms: f64) -> Self {
        let mut window = Window::new(template.clone()).in_context(Context::Widgets);
        if let Some(name) = name {
            window.caption("furni_name", name);
        }
        let minimized = Window::new(minimized.clone()).in_context(Context::Widgets);
        Self { furni_id, window, minimized, anchor: Anchor::default(), fade: ContextFade::new(now_ms, true), mouse_over: false }
    }

    pub fn active(&mut self, minimized: bool) -> &mut Window {
        if minimized { &mut self.minimized } else { &mut self.window }
    }
}

pub fn classify(path: &[String], minimized: bool) -> Click {
    let on = |name: &str| path.iter().any(|p| p == name);
    match () {
        _ if minimized && on(MINIMIZE) => Click::Maximize,
        _ if on(MINIMIZE) => Click::Minimize,
        _ if on("button") && on(USE) => Click::Use,
        _ => Click::Other,
    }
}

pub fn paint_states(window: &mut Window) {
    let Some(list) = window.node_mut(BUTTONS) else { return };
    for item in &mut list.children {
        let Some(button) = item.children.iter_mut().find(|c| &*c.name == "button") else { continue };
        button.color = Some(match button.state {
            State::Hovering | State::Pressed => BUTTON_HOVER,
            _ => BUTTON_DEFAULT,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn clicks_map_to_menu_actions() {
        assert_eq!(classify(&path(&["border", "buttons", "use", "button"]), false), Click::Use);
        assert_eq!(classify(&path(&["border", "minimize"]), false), Click::Minimize);
        assert_eq!(classify(&path(&["minimize"]), true), Click::Maximize);
        assert_eq!(classify(&path(&["border"]), false), Click::Other);
    }
}
