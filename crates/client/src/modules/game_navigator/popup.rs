use assets::gamedata::Variables;
use proto::messages::{GuestRoom, RoomAd};
use ui::layout::Node;
use ui::window::Window;

use super::group_marks::GroupMarks;
use super::thumbnails::{Picture, Pictures};
use crate::content::UiContent;
use crate::host::Ctx;
use crate::imaging::badge_slots::BadgeSlots;
use crate::modules::game_messenger::time::friendly_text;

const THUMBNAIL_NODE: &str = "room_thumbnail";
const DEFAULT_THUMBNAIL: &str = "newnavigator_default_room";
const HIDE_DELAY_MS: f32 = 4000.0;
const BADGE_NODE: &str = "room_group_badge";
const FRIENDLY_THRESHOLD: f64 = 3.0;
const SECONDS_PER_MINUTE: f64 = 60.0;
const GROUP_MODE: [&str; 3] = ["group_mode_admin", "group_mode_size", "group_mode_furnish"];

fn trading_key(mode: i32) -> &'static str {
    match mode {
        2 => "trading.mode.free",
        1 => "trading.mode.controller",
        0 => "trading.mode.not.allowed",
        _ => "",
    }
}

fn icon(kind: &str, on: bool) -> String {
    format!("newnavigator_icon_{kind}_{}", if on { "yes" } else { "no" })
}

fn property(template: &Node, name: String, value: String, index: usize) -> Node {
    let mut node = template.clone();
    node.name = format!("property_{index}").into();
    if let Some(n) = node.find_mut("property_name") {
        n.caption = name;
    }
    if let Some(n) = node.find_mut("property_value") {
        n.caption = value;
    }
    node
}

fn tag(template: &Node, text: &str, index: usize) -> Node {
    let mut node = template.find("tag_region").cloned().unwrap_or_else(|| template.clone());
    node.name = format!("tag_{index}").into();
    if let Some(n) = node.find_mut("tag_text") {
        n.caption = format!("#{text}");
    }
    node
}

fn tag_widths(template: &Node) -> (i32, i32) {
    let region = template.find("tag_region");
    (region.map_or(0, |r| r.rect.w), region.and_then(|r| r.find("tag_text")).map_or(0, |t| t.rect.w))
}

pub struct PopupOptions<'a> {
    pub own_name: &'a str,
    pub report_enabled: bool,
    pub ranking_enabled: bool,
    pub thumbnail: Option<String>,
    pub group: Option<GroupMarks>,
    pub variables: &'a Variables,
}

fn event_texts(ad: &RoomAd, text: impl Fn(&str) -> String) -> (String, String) {
    let left = friendly_text(|key| Some(text(key)), f64::from(ad.expires_in_min) * SECONDS_PER_MINUTE, "", FRIENDLY_THRESHOLD);
    let name = format!("{}: {}", text("navigator.eventsettings.name"), ad.name);
    let description = format!("{}: {}\n{}{left}", text("navigator.eventsettings.desc"), ad.description, text("roomad.event.expiration_time"));
    (name, description)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PopupClick {
    Report,
    Owner,
    Group(i32),
    Tag(String),
    Settings,
    Favourite,
    Home,
}

pub struct RoomInfoPopup {
    pub window: Window,
    pub room_id: i32,
    pub room_name: String,
    pub owner_id: i32,
    pub group_id: i32,
    tags: Vec<String>,
    favourite: Option<bool>,
    home: Option<bool>,
    hide_in_ms: f32,
    pictures: Pictures,
    badge: BadgeSlots,
    tag_widths: (i32, i32),
}

impl RoomInfoPopup {
    pub fn new(ui: &UiContent, room: &GuestRoom, options: PopupOptions, text: impl Fn(&str) -> String) -> Self {
        let mut window = Window::new(ui.room_info.root.clone());
        let group = room.group.as_ref().filter(|g| !g.badge.is_empty());
        window.show("room_owner_region", room.show_owner);
        window.show("room_group_region", group.is_some());
        window.show("room_group_owner_container", group.is_some() || room.show_owner);
        window.caption("room_name", room.name.clone());
        window.caption("room_desc", room.description.clone());
        window.caption("owner_name", room.owner_name.clone());
        window.caption("group_name", group.map(|g| g.name.clone()).unwrap_or_default());
        window.show("settings_container", room.owner_name == options.own_name);
        window.show("report_container", options.report_enabled && room.owner_name != options.own_name);
        let ad = room.ad.as_ref().filter(|ad| ad.expires_in_min > 0);
        window.show("event_info", ad.is_some());
        if let Some(ad) = ad {
            let (name, description) = event_texts(ad, &text);
            window.caption("event_name", name);
            window.caption("event_desc", description);
        }
        let mut badge = BadgeSlots::default();
        window.show(BADGE_NODE, group.is_some());
        if let Some(group) = group {
            badge.show(BADGE_NODE.to_owned(), &group.badge);
        }
        for name in GROUP_MODE {
            window.show(name, false);
        }
        for (name, icon) in options.group.filter(|_| group.is_some()).map(|marks| marks.icons(options.variables)).into_iter().flatten() {
            if let (Some(node), Some(icon)) = (window.node_mut(name), icon) {
                node.visible = true;
                node.vars.insert("asset_uri".into(), icon.into());
            }
        }
        if let Some(n) = window.node_mut(THUMBNAIL_NODE) {
            n.vars.insert("asset_uri".into(), DEFAULT_THUMBNAIL.into());
        }
        let mut properties = vec![(text("navigator.roompopup.property.trading"), text(trading_key(room.trade_mode)))];
        if options.ranking_enabled {
            properties.push((text("navigator.roompopup.property.ranking"), room.ranking.to_string()));
        }
        properties.push((text("navigator.roompopup.property.max_users"), room.max_users.to_string()));
        let rows: Vec<Node> =
            properties.into_iter().enumerate().map(|(i, (name, value))| property(&ui.room_property.root, name, value, i)).collect();
        if let Some(list) = window.node_mut("properties") {
            list.children = rows;
        }
        let tags: Vec<Node> = room.tags.iter().enumerate().map(|(i, t)| tag(&ui.room_tag.root, t, i)).collect();
        if let Some(list) = window.node_mut("tag_list") {
            list.children = tags;
        }
        window.arrange();
        let mut pictures = Pictures::default();
        if let Some(url) = options.thumbnail {
            pictures.want(Picture { node: THUMBNAIL_NODE.into(), url });
        }
        Self {
            window,
            room_id: room.id,
            room_name: room.name.clone(),
            owner_id: room.owner_id,
            group_id: group.map_or(0, |g| g.id),
            tags: room.tags.clone(),
            favourite: None,
            home: None,
            hide_in_ms: HIDE_DELAY_MS,
            pictures,
            badge,
            tag_widths: tag_widths(&ui.room_tag.root),
        }
    }

    pub fn classify(&self, path: &[String]) -> Option<PopupClick> {
        let has = |name: &str| path.iter().any(|n| n == name);
        if let Some(i) = path.iter().find_map(|n| n.strip_prefix("tag_").and_then(|i| i.parse::<usize>().ok())) {
            return self.tags.get(i).cloned().map(PopupClick::Tag);
        }
        Some(match () {
            _ if has("report_region") => PopupClick::Report,
            _ if has("room_owner_region") => PopupClick::Owner,
            _ if has("room_group_region") => PopupClick::Group(self.group_id),
            _ if has("settings_region") => PopupClick::Settings,
            _ if has("favorite_region") => PopupClick::Favourite,
            _ if has("home_region") => PopupClick::Home,
            _ => return None,
        })
    }

    pub fn is_favourite(&self, favourites: &[i32]) -> bool {
        self.favourite.unwrap_or_else(|| favourites.contains(&self.room_id))
    }

    pub fn is_home(&self, home_room: i32) -> bool {
        self.home.unwrap_or(home_room == self.room_id)
    }

    pub fn set_favourite(&mut self, favourite: bool) {
        self.favourite = Some(favourite);
        self.set_icon("favorite_icon", icon("fav", favourite));
    }

    pub fn set_home(&mut self, home: bool) {
        self.home = Some(home);
        self.set_icon("home_icon", icon("home", home));
    }

    pub fn refresh(&mut self, favourites: &[i32], home_room: i32) {
        let (favourite, home) = (self.is_favourite(favourites), self.is_home(home_room));
        self.set_icon("favorite_icon", icon("fav", favourite));
        self.set_icon("home_icon", icon("home", home));
    }

    pub fn reset_home(&mut self, home_room: i32) {
        self.home = None;
        let home = self.is_home(home_room);
        self.set_icon("home_icon", icon("home", home));
    }

    fn set_icon(&mut self, name: &str, asset: String) {
        if let Some(n) = self.window.node_mut(name) {
            n.vars.insert("asset_uri".into(), asset.into());
        }
    }

    pub fn resolve(&mut self, ctx: &mut Ctx, ui: &UiContent) {
        self.pictures.resolve(&mut self.window, &mut ctx.state.assets, ui);
        self.badge.load(ctx, &mut self.window.root);
    }

    pub fn show(&mut self, anchor: Option<(i32, i32)>, ui: &UiContent, state: &mut crate::host::State) {
        if let Some(anchor) = anchor {
            self.place(anchor, state.screen.size());
        }
        crate::windows::autosize(&mut self.window, ui, &mut state.text);
        self.fit_tags();
        state.ui.activate(self.window.id());
    }

    fn fit_tags(&mut self) {
        let (region, text) = self.tag_widths;
        let Some(list) = self.window.node_mut("tag_list") else { return };
        for tag in &mut list.children {
            let grown = tag.find("tag_text").map_or(0, |t| t.rect.w - text);
            tag.rect.w = region + grown;
        }
        self.window.arrange();
    }

    pub fn expired(&mut self, dt: f32, (x, y): (i32, i32)) -> bool {
        self.hide_in_ms -= dt * 1000.0;
        self.hide_in_ms < 0.0 && !self.window.contains(x, y)
    }

    pub fn place(&mut self, anchor: (i32, i32), screen: (i32, i32)) {
        let b = self.window.root.rect;
        let x = anchor.0.min(screen.0 - b.w).max(0);
        let y = (anchor.1 - b.h / 2).clamp(0, (screen.1 - b.h).max(0));
        self.window.origin = (x - b.x, y - b.y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_use_the_region_of_the_tag_layout() {
        let mut root = Node { name: "tag_container".into(), ..Node::default() };
        root.rect.w = 140;
        let mut region = Node { name: "tag_region".into(), ..Node::default() };
        region.rect.x = 108;
        region.children.push(Node { name: "tag_text".into(), ..Node::default() });
        root.children.push(region);
        let node = tag(&root, "music", 2);
        assert_eq!((&*node.name, node.children[0].caption.as_str()), ("tag_2", "#music"));
        assert_eq!(icon("fav", true), "newnavigator_icon_fav_yes");
        assert_eq!(icon("home", false), "newnavigator_icon_home_no");
    }

    #[test]
    fn events_tell_their_name_their_text_and_what_is_left() {
        let ad = RoomAd { name: "Party".into(), description: "Bring hats".into(), expires_in_min: 90 };
        let (name, description) = event_texts(&ad, |key| if key == "friendlytime.minutes" { "%amount% min".into() } else { format!("<{key}>") });
        assert_eq!(name, "<navigator.eventsettings.name>: Party");
        assert_eq!(description, "<navigator.eventsettings.desc>: Bring hats\n<roomad.event.expiration_time>90 min");
    }
}
