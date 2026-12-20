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
const JOIN: &str = "join";
const HOME_ROOM: &str = "home_room";
const OPEN_FORUM: &str = "open_forum";
const PROFILE_LINK: &str = "profile_link";
const GUILD_NAME: &str = "name";
const TOOL_TIP_CAPTION: &str = "tool_tip_caption";
const TOOL_TIP_DELAY: &str = "tool_tip_delay";
const PROFILE_TOOL_TIP_DELAY: &str = "100";
pub const PROFILE_TOOL_TIP_KEY: &str = "infostand.profile.link.tooltip";
pub const PROFILE_TOOL_TIP_DEFAULT: &str = "Click to view profile";
pub const NAME_KEY: &str = "furni.generic_usable.name";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Use,
    Join,
    HomeRoom,
    OpenForum,
    Profile,
    Minimize,
    Maximize,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Usable,
    Guild(Guild),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Guild {
    pub guild_id: i32,
    pub home_room_id: i32,
    pub user_is_member: bool,
    pub has_readable_forum: bool,
}

pub struct UsableMenu {
    pub furni_id: i32,
    pub kind: Kind,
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
        Self { furni_id, kind: Kind::Usable, window, minimized, anchor: Anchor::default(), fade: ContextFade::new(now_ms, true), mouse_over: false }
    }

    pub fn guild(template: &Node, minimized: &Node, furni_id: i32, name: String, tool_tip: String, guild: Guild, now_ms: f64) -> Self {
        let mut window = Window::new(template.clone()).in_context(Context::Widgets);
        window.caption(GUILD_NAME, name);
        if let Some(link) = window.node_mut(PROFILE_LINK) {
            link.vars.insert(TOOL_TIP_CAPTION.into(), tool_tip.into());
            link.vars.insert(TOOL_TIP_DELAY.into(), PROFILE_TOOL_TIP_DELAY.into());
        }
        window.show(JOIN, !guild.user_is_member);
        window.show(OPEN_FORUM, guild.has_readable_forum);
        let minimized = Window::new(minimized.clone()).in_context(Context::Widgets);
        Self {
            furni_id,
            kind: Kind::Guild(guild),
            window,
            minimized,
            anchor: Anchor::default(),
            fade: ContextFade::new(now_ms, false),
            mouse_over: false,
        }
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
        _ if on("button") && on(JOIN) => Click::Join,
        _ if on("button") && on(HOME_ROOM) => Click::HomeRoom,
        _ if on("button") && on(OPEN_FORUM) => Click::OpenForum,
        _ if on(PROFILE_LINK) => Click::Profile,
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
        assert_eq!(classify(&path(&["border", "buttons", "join", "button", "label"]), false), Click::Join);
        assert_eq!(classify(&path(&["border", "buttons", "home_room", "button"]), false), Click::HomeRoom);
        assert_eq!(classify(&path(&["border", "buttons", "open_forum", "button"]), false), Click::OpenForum);
        assert_eq!(classify(&path(&["border", "profile_link", "name"]), false), Click::Profile);
    }
}
