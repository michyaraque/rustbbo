use ui::window::Window;

use super::pet_view;
use super::user_view::Content;
use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::modules::game_inventory::badges_view::badge_url;

pub const BOT_BADGE: &str = "BOT";
pub const RENTABLE_BOT_BADGE: &str = "RENTABLE_BOT";
const BADGE: &str = "badge";
const ITEM_SPACER: i32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    User,
    Bot,
    Rentable,
}

pub fn prepare_rentable(window: &mut Window) {
    if let Some(node) = window.node_mut(BADGE) {
        crate::modules::game_group::info::view::badge_widget(node, None);
    }
    if let Some(home) = window.node_mut("home_icon") {
        home.vars.remove("asset_uri");
    }
    window.show("expire_time_left", false);
    window.show("expire_time_info", false);
}

pub fn apply_rentable(window: &mut Window, content: &Content, ui: &UiContent, text: &mut TextCache) {
    window.caption("name_text", content.name.clone());
    window.show("name_text", true);
    window.caption("description_text", content.motto.clone());
    window.show("description_text", true);
    window.show("owner_text", content.owner.is_some());
    window.caption("owner_text", content.owner.clone().unwrap_or_default());
    let hand = content.hand_item.is_some();
    window.show("handitem_spacer", hand);
    window.show("handitem_text", hand);
    if let Some(node) = window.node_mut("handitem_text") {
        if let Some(item) = content.hand_item.as_ref() {
            node.caption = item.clone();
        }
        node.rect.h = crate::windows::text_height(ui, text, node) + ITEM_SPACER;
    }
    let badge = content.badges.first().cloned().flatten();
    if let Some(node) = window.node_mut(BADGE) {
        node.vars.insert("asset_uri".into(), badge.as_deref().map(badge_url).unwrap_or_default().into());
        node.visible = badge.is_some();
    }
    crate::windows::autosize(window, ui, text);
    pet_view::arrange_buttons(window, &content.buttons, true);
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Viewer {
    pub room_owner: bool,
    pub any_controller: bool,
    pub controller: bool,
    pub play_testing: bool,
}

pub fn rentable_buttons(owner_id: i32, viewer: Viewer) -> Vec<&'static str> {
    let Viewer { room_owner, any_controller, controller, play_testing } = viewer;
    let owned = owner_id > -1;
    let mut shown = Vec::new();
    if owned && !play_testing && (controller || room_owner || any_controller) {
        shown.extend(["move", "rotate"]);
    }
    if owned && (room_owner || any_controller) {
        shown.push("pick");
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rentable_bot_buttons_follow_the_room_rights() {
        let owner = Viewer { room_owner: true, ..Viewer::default() };
        assert_eq!(rentable_buttons(4, owner), vec!["move", "rotate", "pick"]);
        assert_eq!(rentable_buttons(4, Viewer { play_testing: true, ..owner }), vec!["pick"]);
        assert_eq!(rentable_buttons(4, Viewer { controller: true, ..Viewer::default() }), vec!["move", "rotate"]);
        assert_eq!(rentable_buttons(-1, Viewer { any_controller: true, controller: true, ..owner }), Vec::<&str>::new());
    }
}
