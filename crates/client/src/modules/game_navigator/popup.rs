use proto::messages::GuestRoom;
use ui::layout::Node;
use ui::window::Window;

use super::thumbnails::Thumbnails;
use crate::content::UiContent;
use crate::engine::assets::AssetStore;

const THUMBNAIL_NODE: &str = "room_thumbnail";
const DEFAULT_THUMBNAIL: &str = "newnavigator_default_room";
const HIDE_DELAY_MS: f32 = 4000.0;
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
    thumbnails: Thumbnails,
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
        window.show("event_info", room.ad.as_ref().is_some_and(|a| a.expires_in_min > 0));
        window.show("room_group_badge", false);
        for name in GROUP_MODE {
            window.show(name, false);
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
        let mut thumbnails = Thumbnails::default();
        if let Some(url) = options.thumbnail {
            thumbnails.want(THUMBNAIL_NODE.into(), None, url);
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
            thumbnails,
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

    pub fn resolve_thumbnail(&mut self, assets: &mut AssetStore, ui: &UiContent) {
        self.thumbnails.resolve(&mut self.window, assets, ui);
    }

    pub fn show(&mut self, anchor: Option<(i32, i32)>, ui: &UiContent, state: &mut crate::host::State) {
        if let Some(anchor) = anchor {
            self.place(anchor, (state.screen.width as i32, state.screen.height as i32));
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
}
