use plugins::events::TextPlace;
use crate::content::localization::Params;
use assets::gamedata::Gamedata;
use proto::messages::RelationshipStatusInfo;
use ui::layout::Node;
use ui::window::{Caret, Context, Window};

use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::windows::words::{Author, letting_read};

pub const BADGE_SLOTS: usize = 5;
const ITEM_SPACER: i32 = 5;
const MOTTO_TEXT_OFFSET: i32 = 3;
const MAX_MOTTO_HEIGHT: i32 = 50;
const MIN_MOTTO_HEIGHT: i32 = 23;
const BORDER_PADDING: i32 = 20;
pub const MOTTO_EDITED_COLOR: &str = "0xaaaaaa";
pub const MOTTO_UNCHANGED_COLOR: &str = "0xffffff";
const LINK_DEFAULT: &str = "0xffffff";
const LINK_HOVER: &str = "0x91c2ff";
const CROCO_WORD: &str = "crikey";
pub const AVATAR_SLOT: &str = "avatar_image";
const RELATIONSHIPS: [(i32, &str); 3] = [(1, "heart"), (2, "smile"), (3, "bobba")];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Content {
    pub name: String,
    pub motto: String,
    pub user_id: Option<i32>,
    pub motto_color: &'static str,
    pub motto_caret: bool,
    pub editable: bool,
    pub badges: [Option<String>; BADGE_SLOTS],
    pub badges_loading: bool,
    pub group_badge: Option<String>,
    pub score: Option<String>,
    pub hand_item: Option<String>,
    pub relationships_enabled: bool,
    pub owner: Option<String>,
    pub buttons: Vec<&'static str>,
}

pub const CLOSE: &str = "close";

pub fn prepare(template: &Node) -> Window {
    let mut window = Window::new(template.clone()).in_context(Context::Widgets);
    if let Some(close) = window.root.find_tag_mut(CLOSE) {
        close.name = CLOSE.into();
    }
    if let Some(image) = window.node_mut(AVATAR_SLOT) {
        image.kind = "bitmap".into();
        image.take_image();
    }
    if let Some(home) = window.node_mut("home_icon") {
        home.kind = "static_bitmap".into();
        home.set_image("icon_home");
        for axis in ["stretched_x", "stretched_y"] {
            home.vars.insert(axis.into(), "false".into());
        }
    }
    for slot in (0..BADGE_SLOTS).map(|i| format!("badge_{i}")).chain(["badge_group".to_string()]) {
        if let Some(node) = window.node_mut(&slot) {
            crate::modules::game_group::info::view::badge_widget(node, None);
        }
    }
    if let Some(container) = window.node_mut("relationship_status_container") {
        container.height_limits.0 = container.rect.h;
    }
    window
}

pub fn apply(window: &mut Window, content: &Content, ui: &UiContent, text: &mut TextCache) {
    if let Some(name) = window.node_mut("name_text") {
        name.caption = content.name.clone();
        name.visible = true;
    }
    window.show("profile_link", true);
    window.show("changemotto.image", content.editable);
    if let Some(motto) = window.node_mut("motto_text") {
        motto.caption = content.motto.clone();
        let author = Author { name: content.name.clone(), id: content.user_id, is_mine: content.editable };
        letting_read(motto, TextPlace::Motto, &author);
        motto.set_text_color(content.motto_color);
        motto.set_caret(Caret::when(content.motto_caret));
        let height = (crate::windows::text_height(ui, text, motto) + ITEM_SPACER).clamp(MIN_MOTTO_HEIGHT, MAX_MOTTO_HEIGHT);
        motto.rect.h = height;
        if let Some(container) = window.node_mut("motto_container") {
            container.resize(container.rect.w, height + MOTTO_TEXT_OFFSET);
        }
    }
    let croco = content.motto.to_lowercase().contains(CROCO_WORD);
    window.show("sticker_croco", croco);
    window.show(AVATAR_SLOT, !croco);
    for (i, badge) in content.badges.iter().enumerate() {
        if let Some(node) = window.node_mut(&format!("badge_{i}")) {
            match badge.as_deref() {
                Some(code) => {
                    node.set_image(crate::modules::game_inventory::badges_view::badge_url(code));
                }
                None => {
                    node.take_image();
                }
            }
            node.visible = badge.is_some() || content.badges_loading;
            node.set_loading(content.badges_loading);
        }
    }
    if let Some(node) = window.node_mut("badge_group") {
        node.visible = content.group_badge.is_some();
        node.set_image(content.group_badge.clone().unwrap_or_default());
    }
    for name in ["score_spacer", "score_text", "score_value"] {
        window.show(name, content.score.is_some());
    }
    if let Some(score) = content.score.as_ref() {
        window.caption("score_value", score.clone());
    }
    let hand = content.hand_item.is_some();
    window.show("handitem_spacer", hand);
    window.show("handitem_txt", hand);
    if let (Some(item), Some(node)) = (content.hand_item.as_ref(), window.node_mut("handitem_txt")) {
        node.caption = item.clone();
        node.rect.h = crate::windows::text_height(ui, text, node) + ITEM_SPACER;
    }
    window.show("relationship_status_container", content.relationships_enabled);
}

pub fn relationships(
    window: &mut Window,
    info: Option<&RelationshipStatusInfo>,
    gamedata: &Gamedata,
    ui: &UiContent,
    text: &mut TextCache,
) {
    if let Some(container) = window.node_mut("relationship_status_container") {
        container.set_loading(info.is_none());
    }
    for (status, name) in RELATIONSHIPS {
        let entry = info.and_then(|i| i.get(status));
        window.show(&format!("relationship_{name}"), info.is_none() || entry.is_some_and(|e| e.friend_count > 0));
        let Some(entry) = entry else { continue };
        window.caption(&format!("{name}_randomusername"), entry.random_friend_name.clone());
        window.show(&format!("{name}_others"), entry.friend_count > 1);
        let others = gamedata.texts.get(&format!("infostand.relstatus.{name}.others")).unwrap_or_default();
        window.caption(&format!("{name}_others"), others.fill_param("amount", &(entry.friend_count - 1).to_string()));
        for part in ["randomusername", "others"] {
            if let Some(node) = window.node_mut(&format!("{name}_{part}")) {
                node.rect.w = crate::windows::fitting_width(ui, text, node);
            }
        }
    }
}

pub fn fit_avatar(window: &mut Window, template: ui::skin::Rect, (width, height): (i32, i32)) {
    if let Some(node) = window.node_mut(AVATAR_SLOT) {
        node.rect = template;
    }
    window.root.resize_child(AVATAR_SLOT, width, height);
}

pub fn relationship_link(path: &[String]) -> Option<i32> {
    RELATIONSHIPS.iter().find(|(_, name)| path.iter().any(|p| *p == format!("{name}_randomusername"))).map(|(status, _)| *status)
}

pub fn hover_name(window: &mut Window) {
    let hovered = window.node_mut("profile_link").is_some_and(|n| n.state == ui::skin::State::Hovering);
    if let Some(name) = window.node_mut("name_text") {
        name.set_text_color(if hovered { LINK_HOVER } else { LINK_DEFAULT });
    }
}

pub fn fit(window: &mut Window) {
    window.arrange();
    let Some(list) = window.node_mut("infostand_element_list") else { return };
    list.rect.h = list.extent;
    let list_h = list.rect.h;
    let Some(border) = window.node_mut("info_border") else { return };
    border.rect.h = list_h + BORDER_PADDING;
    let (width, height) = (border.rect.w, border.rect.h);
    window.root.rect.w = width;
    window.root.rect.h = height;
    window.arrange();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stand_keeps_the_room_of_the_relationships_when_there_are_none() {
        let mut window = prepare(&crate::views::fixture(include_str!("views/user_view.html")));
        let rows = ["relationship_heart", "relationship_smile", "relationship_bobba"];
        let height = |window: &mut Window, shown: bool| {
            rows.iter().for_each(|row| window.show(row, shown));
            fit(window);
            window.root.rect.h
        };
        let with_all = height(&mut window, true);
        assert_eq!(height(&mut window, false), with_all);
    }

    #[test]
    fn relationship_links_resolve_their_status() {
        let path: Vec<String> = ["info_border", "relationship_smile", "smile_randomusername"].iter().map(|s| s.to_string()).collect();
        assert_eq!(relationship_link(&path), Some(2));
        assert_eq!(relationship_link(&["name_text".to_string()]), None);
    }
}
