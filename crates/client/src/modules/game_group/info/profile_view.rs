use proto::messages::{ExtendedProfile, GroupEntry, OnlineStatus, RelationshipStatusInfo};
use ui::layout::Node;
use ui::window::Window;

use super::view::{Texts, badge_widget, bitmap_slot};
use crate::content::GroupLayouts;

pub const AVATAR_SLOT: &str = "avatar_image";
pub const BADGE_SLOTS: usize = 5;
pub const CLOSE: &str = "header_button_close";
pub const GROUP_PREFIX: &str = "profile_group_";
pub const RELATIONSHIPS: [(i32, &str); 3] = [(1, "heart"), (2, "smile"), (3, "bobba")];
pub const DEFAULT_FIGURE: &str = "hd-180-1.ch-210-66.lg-270-82.sh-290-81";
const GROUP_CONTAINER: &str = "group_cont";
const GROUPS_LIST: &str = "groups_list";
const ITEMLIST: &str = "_ITEMLIST";
const CLOSE_TAG: &str = "close";
const CHANGE_NAME_KEY: &str = "help.tutorial.button.changename";
const CHANGE_NAME_FALLBACK: &str = "Change Name";
const DETAILS_PADDING: i32 = 6;
const RARITY_TEXT_COLOR: &str = "0xffffff";
const OWNER_COUNT_CAP: i32 = 1000;
const UNCOMMON: i32 = 1;
const UNCOMMON_KEY: &str = "badge.rarity.uncommon";
const UNCOMMON_COLOR: u32 = 16758605;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Close,
    AddFriend,
    Rooms,
    ChangeLooks,
    ChangeBadges,
    ChangeName,
    BadgeCount,
    Block,
    Unblock,
    Relationship(i32),
    ViewGroups,
    SelectGroup(usize),
    MakeFavourite(usize),
    ClearFavourite(usize),
}

fn group_index(path: &[String]) -> Option<usize> {
    path.iter().find_map(|p| p.strip_prefix(GROUP_PREFIX).and_then(|i| i.parse().ok()))
}

pub fn classify(path: &[String]) -> Option<Action> {
    path.iter().rev().find_map(|name| {
        Some(match name.as_str() {
            CLOSE => Action::Close,
            "addasfriend_button" => Action::AddFriend,
            "rooms_button" => Action::Rooms,
            "change_looks" => Action::ChangeLooks,
            "change_badges" => Action::ChangeBadges,
            "change_own_name" => Action::ChangeName,
            "badgeCountRegion" => Action::BadgeCount,
            "block_button" => Action::Block,
            "blocked_html" => Action::Unblock,
            "view_groups_button" => Action::ViewGroups,
            "clear_favourite" => Action::ClearFavourite(group_index(path)?),
            "make_favourite" => Action::MakeFavourite(group_index(path)?),
            "bg_region" => Action::SelectGroup(group_index(path)?),
            other => {
                let status = other.strip_suffix("_friend_name_link_region")?;
                Action::Relationship(RELATIONSHIPS.iter().find(|(_, n)| *n == status)?.0)
            }
        })
    })
}

pub fn badge_slot(path: &[String]) -> Option<usize> {
    path.iter().find_map(|p| p.strip_prefix("badge_").and_then(|i| i.parse().ok())).filter(|&i| i < BADGE_SLOTS)
}

pub fn head_slot(status: &str) -> String {
    format!("{status}_head")
}

pub fn build(layouts: &GroupLayouts) -> Window {
    let mut root = layouts.profile.root.clone();
    if let Some(close) = root.find_tag_mut(CLOSE_TAG) {
        close.name = CLOSE.into();
    }
    if let Some(image) = root.find_mut(AVATAR_SLOT) {
        bitmap_slot(image, AVATAR_SLOT.into());
    }
    for (_, status) in RELATIONSHIPS {
        let slot = head_slot(status);
        if let Some(head) = root.find_mut(&slot) {
            bitmap_slot(head, slot);
        }
    }
    for i in 0..BADGE_SLOTS {
        if let Some(node) = root.find_mut(&format!("badge_{i}")) {
            badge_widget(node, None);
        }
    }
    let mut window = Window::new(root);
    window.visible = false;
    window.arrange();
    window
}

pub fn fit_figure(window: &mut Window, name: &str, base: ui::skin::Rect, (width, height): (i32, i32)) {
    if let Some(node) = window.node_mut(name) {
        node.rect = base;
        node.resize_aligned(width, height);
    }
}

pub struct Header<'a> {
    pub texts: &'a Texts,
    pub own: bool,
    pub can_ask: bool,
    pub blocked: bool,
    pub activity_points: bool,
    pub last_login: String,
}

pub fn fill_header(window: &mut Window, data: &ExtendedProfile, h: &Header) {
    let hidden = data.hidden && !h.own;
    let friendly = data.is_friend || h.own;
    let texts = h.texts;
    window.caption("motto_txt", data.motto.clone());
    window.show("friend_request_sent_txt", data.friend_request_sent);
    window.show("online_icon", data.online == OnlineStatus::Online);
    window.show("offline_icon", data.online == OnlineStatus::Offline);
    window.show("hidden_icon", data.online == OnlineStatus::Hidden);
    window.caption("user_name", texts.with("extendedprofile.username", &[("username", &data.name)]));
    window.caption("user_created", texts.with("extendedprofile.created", &[("created", &data.creation_date)]));
    window.caption(
        "user_activity_points",
        texts.with("extendedprofile.activitypoints", &[("activitypoints", &data.achievement_score.to_string())]),
    );
    window.show("user_activity_points", h.activity_points);
    window.caption("user_last_login", texts.with("extendedprofile.last.login", &[("lastlogin", &h.last_login)]));
    let friends = if data.friend_count == -1 { "-".to_string() } else { data.friend_count.to_string() };
    window.caption("friend_count", texts.with("extendedprofile.friends.count", &[("count", &friends)]));
    window.show("bottom", !hidden);
    window.show("full_profile_hidden", hidden);
    window.show("addasfriend_button", !data.is_friend && !data.friend_request_sent && !h.own && h.can_ask);
    window.show("ok_icon", friendly);
    window.show("status_txt", friendly);
    window.caption("status_txt", texts.get(if data.is_friend { "extendedprofile.friend" } else { "extendedprofile.me" }));
    window.show("change_own_attributes", h.own);
    let change_name = texts.0.texts.get(CHANGE_NAME_KEY).unwrap_or_else(|| CHANGE_NAME_FALLBACK.into());
    window.caption("change_own_name", change_name);
    window.caption("levelValue", data.account_level.to_string());
    window.caption("badgeCount", data.total_badges.to_string());
    window.show("badgeRank", data.total_badges_rank >= 0);
    if data.total_badges_rank >= 0 {
        window.caption("badgeRank", format!("(#{})", data.total_badges_rank));
    }
    window.caption("starGemCount", data.star_gems.to_string());
    window.show("blocked_container", h.blocked);
    window.show("block_button", !h.own);
}

fn group_entry(template: &Node, index: usize, group: &GroupEntry, own: bool, badge: Option<&str>) -> Node {
    let mut node = template.clone();
    node.name = format!("{GROUP_PREFIX}{index}").into();
    if let Some(n) = node.find_mut("clear_favourite") {
        n.visible = group.favourite && own;
    }
    if let Some(n) = node.find_mut("make_favourite") {
        n.visible = !group.favourite && own;
    }
    if let Some(n) = node.find_mut("group_pic_bitmap") {
        badge_widget(n, badge);
    }
    node
}

fn list_items(window: &mut Window) -> Option<&mut Node> {
    let list = window.node_mut(GROUPS_LIST)?;
    if list.find_tag(ITEMLIST).is_some() { list.find_tag_mut(ITEMLIST) } else { Some(list) }
}

pub fn fill_groups(
    window: &mut Window,
    layouts: &GroupLayouts,
    data: &ExtendedProfile,
    own: bool,
    mut badge: impl FnMut(&str) -> Option<String>,
    texts: &Texts,
) {
    window.show(GROUPS_LIST, !data.groups.is_empty());
    let template = &layouts.group_entry.root;
    let entries: Vec<Node> =
        data.groups.iter().enumerate().map(|(i, g)| group_entry(template, i, g, own, badge(&g.badge_code).as_deref())).collect();
    if let Some(items) = list_items(window) {
        items.scroll = 0;
        items.children = entries;
    }
    window.caption("total_group_count", texts.with("extendedprofile.groups.count", &[("count", &data.groups.len().to_string())]));
    if data.groups.is_empty() {
        let mut empty = layouts.no_groups.root.clone();
        if let Some(caption) = empty.find_mut("no_groups_caption") {
            caption.caption = texts.get(if own { "extendedprofile.nogroups.me" } else { "extendedprofile.nogroups.user" });
        }
        if let Some(button) = empty.find_mut("view_groups_button") {
            button.visible = true;
        }
        set_group_panel(window, empty);
    }
    window.arrange();
}

pub fn set_group_panel(window: &mut Window, panel: Node) {
    if let Some(container) = window.node_mut(GROUP_CONTAINER) {
        container.children = vec![panel];
    }
}

pub fn group_panel(layouts: &GroupLayouts) -> Node {
    layouts.info.root.clone()
}

pub fn select_group(window: &mut Window, data: &ExtendedProfile, selected: i32) {
    let Some(items) = list_items(window) else { return };
    for (node, group) in items.children.iter_mut().zip(&data.groups) {
        let on = group.group_id == selected;
        if let Some(n) = node.find_mut("bg_selected_bitmap") {
            n.visible = on;
        }
        if let Some(n) = node.find_mut("bg_unselected_bitmap") {
            n.visible = !on;
        }
    }
}

pub fn set_badge(window: &mut Window, slot: usize, code: Option<&str>) {
    if let Some(node) = window.node_mut(&format!("badge_{slot}")) {
        node.vars.insert("asset_uri".into(), code.map(crate::modules::game_inventory::badges_view::badge_url).unwrap_or_default().into());
    }
}

pub fn set_loading(window: &mut Window, badges: bool, relationships: bool, group: bool) {
    let mut mark = |name: &str, on: bool| {
        if let Some(node) = window.node_mut(name).filter(|n| n.is_loading() != on) {
            node.set_loading(on);
        }
    };
    for slot in 0..BADGE_SLOTS {
        mark(&format!("badge_{slot}"), badges);
    }
    for (_, name) in RELATIONSHIPS {
        mark(&format!("relationship_{name}"), relationships);
    }
    mark(GROUP_CONTAINER, group);
}

pub fn fill_relationships(window: &mut Window, info: &RelationshipStatusInfo, texts: &Texts) {
    window.show("rel_status_label_txt", true);
    for (status, name) in RELATIONSHIPS {
        let entry = info.get(status).filter(|e| e.friend_count > 0);
        let (link, head, others) = (format!("{name}_friend_name_link_text"), head_slot(name), format!("{name}_txt"));
        match entry {
            Some(e) => {
                window.caption(&link, e.random_friend_name.clone());
                window.show(&head, true);
                let more = e.friend_count > 1;
                window.show(&others, more);
                if more {
                    window.caption(
                        &others,
                        texts.with(&format!("extendedprofile.relstatus.others.{name}"), &[("count", &(e.friend_count - 1).to_string())]),
                    );
                }
            }
            None => {
                window.show(&head, false);
                window.caption(&link, texts.get("extendedprofile.add.friends"));
                window.caption(&others, texts.get("extendedprofile.no.friends.in.this.category"));
                window.show(&others, true);
            }
        }
    }
    window.arrange();
}

pub fn rarity_label_key(rarity: i32, uncommon: bool) -> &'static str {
    if uncommon && rarity == UNCOMMON { UNCOMMON_KEY } else { crate::modules::game_inventory::badges::rarity_key(rarity) }
}

pub fn rarity_tag_color(rarity: i32, uncommon: bool) -> u32 {
    if uncommon && rarity == UNCOMMON { UNCOMMON_COLOR } else { crate::modules::game_inventory::badges::rarity_tag_color(rarity) }
}

pub fn shows_owner_count(count: i32) -> bool {
    count > 0 && count < OWNER_COUNT_CAP
}

pub fn format_owner_count(count: i32) -> String {
    if count >= OWNER_COUNT_CAP { format!("{OWNER_COUNT_CAP}+") } else { count.to_string() }
}

pub struct BadgeDetails {
    pub name: String,
    pub description: String,
    pub rarity: String,
    pub rarity_color: u32,
    pub owners: Option<String>,
}

pub fn badge_details(layouts: &GroupLayouts, details: &BadgeDetails) -> Window {
    let mut window = Window::new(layouts.profile_badge_details.root.clone());
    window.root.rect.x = 0;
    window.root.rect.y = 0;
    window.caption("name", details.name.clone());
    window.show("description", !details.description.is_empty());
    window.caption("description", details.description.clone());
    window.show("rarity_tag", true);
    window.show("rarity_border", false);
    if let Some(rarity) = window.node_mut("rarity") {
        rarity.caption = details.rarity.clone();
        rarity.vars.insert("text_color".into(), RARITY_TEXT_COLOR.into());
    }
    if let Some(tag) = window.node_mut("rarity_tag") {
        tag.color = Some(details.rarity_color);
    }
    window.show("owner_count", details.owners.is_some());
    window.caption("owner_count", details.owners.clone().unwrap_or_default());
    window
}

pub fn fit_badge_details(window: &mut Window) {
    window.arrange();
    let Some(list) = window.root.find("details_list").map(|l| l.rect) else { return };
    window.root.rect.h = list.y + list.h + DETAILS_PADDING;
    window.arrange();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(p: &[&str]) -> Vec<String> {
        p.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn clicks_resolve_to_profile_actions() {
        assert_eq!(classify(&path(&["frame", "rooms_button", "rooms_link_text"])), Some(Action::Rooms));
        assert_eq!(classify(&path(&["frame", "groups_list", "profile_group_2", "make_favourite", "icon"])), Some(Action::MakeFavourite(2)));
        assert_eq!(classify(&path(&["frame", "groups_list", "profile_group_1", "bg_region"])), Some(Action::SelectGroup(1)));
        assert_eq!(classify(&path(&["frame", "relationship_smile", "smile_friend_name_link_region"])), Some(Action::Relationship(2)));
        assert_eq!(classify(&path(&["frame", "group_cont", "members_region"])), None);
        assert_eq!(badge_slot(&path(&["frame", "badges", "badge_3"])), Some(3));
        assert_eq!(badge_slot(&path(&["frame", "badges", "badge_7"])), None);
    }

    #[test]
    fn rarity_follows_the_uncommon_flag() {
        assert_eq!(rarity_label_key(1, true), UNCOMMON_KEY);
        assert_eq!(rarity_label_key(1, false), "badge.rarity.common");
        assert_eq!(rarity_tag_color(1, true), UNCOMMON_COLOR);
        assert_eq!(rarity_tag_color(0, true), 0x777777);
        assert!(shows_owner_count(250) && !shows_owner_count(0) && !shows_owner_count(1000));
        assert_eq!(format_owner_count(1500), "1000+");
    }
}
