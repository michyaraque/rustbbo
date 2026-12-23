use ui::layout::Node;
use ui::window::{Context, Window};

pub use crate::widgets::context_menu::buttons::BUTTONS;
use crate::widgets::context_menu::buttons;
use crate::widgets::context_menu::anchor::Anchor;
use crate::widgets::context_menu::fade::context_fade;
use ui::animation::{DelayedFade, Fading};

pub const MENU_OFFSET: i32 = 4;
const MINIMIZE: &str = "minimize";
const USE: &str = "use";
const USE_LABEL: &str = "label";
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
pub const OPEN_BOX_KEY: &str = "mysterybox.context.owner.use";
pub const USE_KEY_KEY: &str = "mysterybox.context.other.use";
pub const NAME_KEY: &str = "furni.generic_usable.name";
pub const RANDOM_TELEPORT_KEY: &str = "furni.random_teleport.name";
pub const FRIEND_FURNI_VIEW: &str = "friendfurni_menu";
pub const RANDOM_TELEPORT_VIEW: &str = "random_teleport_menu";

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
    FriendFurni,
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
    pub fade: DelayedFade,
    pub mouse_over: bool,
}

impl UsableMenu {
    pub fn new(template: &Node, minimized: &Node, furni_id: i32, name: Option<String>, now_ms: f64) -> Self {
        let mut window = Window::new(template.clone()).in_context(Context::Widgets);
        if let Some(name) = name {
            window.caption("furni_name", name);
        }
        let minimized = Window::new(minimized.clone()).in_context(Context::Widgets);
        Self { furni_id, kind: Kind::Usable, window, minimized, anchor: Anchor::default(), fade: context_fade(now_ms, Fading::Fades), mouse_over: false }
    }

    pub fn only_additions(template: &Node, minimized: &Node, furni_id: i32, name: Option<String>, now_ms: f64) -> Self {
        let mut menu = Self::new(template, minimized, furni_id, name, now_ms);
        menu.window.show(USE, false);
        menu.fade = context_fade(now_ms, Fading::Stays);
        menu
    }

    pub fn mystery_box(template: &Node, minimized: &Node, furni_id: i32, use_caption: String, now_ms: f64) -> Self {
        let mut menu = Self::new(template, minimized, furni_id, None, now_ms);
        menu.window.caption(USE_LABEL, use_caption);
        menu
    }

    pub fn friend_furni(template: &Node, minimized: &Node, furni_id: i32, now_ms: f64) -> Self {
        Self { kind: Kind::FriendFurni, ..Self::new(template, minimized, furni_id, None, now_ms) }
    }

    pub fn guild(template: &Node, minimized: &Node, furni_id: i32, name: String, tool_tip: String, guild: Guild, now_ms: f64) -> Self {
        let mut window = Window::new(template.clone()).in_context(Context::Widgets);
        window.caption(GUILD_NAME, name);
        if let Some(link) = window.node_mut(PROFILE_LINK) {
            link.vars.insert(TOOL_TIP_CAPTION.into(), tool_tip.into());
            link.vars.insert(TOOL_TIP_DELAY.into(), PROFILE_TOOL_TIP_DELAY.into());
        }
        buttons::show_button(&mut window, JOIN, !guild.user_is_member, true);
        buttons::show_button(&mut window, OPEN_FORUM, guild.has_readable_forum, true);
        let minimized = Window::new(minimized.clone()).in_context(Context::Widgets);
        Self {
            furni_id,
            kind: Kind::Guild(guild),
            window,
            minimized,
            anchor: Anchor::default(),
            fade: context_fade(now_ms, Fading::Stays),
            mouse_over: false,
        }
    }

    pub fn active(&mut self, minimized: bool) -> &mut Window {
        if minimized { &mut self.minimized } else { &mut self.window }
    }
}

pub fn classify(path: &[String], minimized: bool) -> Click {
    let on = |name: &str| path.iter().any(|p| p == name);
    match buttons::clicked_button(path) {
        _ if minimized && on(MINIMIZE) => Click::Maximize,
        _ if on(MINIMIZE) => Click::Minimize,
        Some(USE) => Click::Use,
        Some(JOIN) => Click::Join,
        Some(HOME_ROOM) => Click::HomeRoom,
        Some(OPEN_FORUM) => Click::OpenForum,
        _ if on(PROFILE_LINK) => Click::Profile,
        _ => Click::Other,
    }
}

pub fn paint_states(window: &mut Window) {
    buttons::paint_items(window, BUTTONS);
    buttons::paint_minimize(window);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(names: &[&str]) -> Vec<String> {
        names.iter().map(ToString::to_string).collect()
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
