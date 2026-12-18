use proto::messages::GuestRoom;
use ui::layout::Node;
use ui::window::Window;

use super::thumbnails::Thumbnails;
use crate::content::UiContent;
use crate::engine::assets::AssetStore;

const THUMBNAIL_NODE: &str = "room_thumbnail";
const DEFAULT_THUMBNAIL: &str = "newnavigator_default_room";
const FAVOURITE_NO: &str = "newnavigator_icon_fav_no";
const HOME_NO: &str = "newnavigator_icon_home_no";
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
    let mut node = template.clone();
    node.name = format!("tag_{index}").into();
    if let Some(n) = node.find_mut("tag_text") {
        n.caption = format!("#{text}");
    }
    node
}

pub struct RoomInfoPopup {
    pub window: Window,
    pub room_id: i32,
    pub room_name: String,
    pub owner_id: i32,
    hide_in_ms: f32,
    thumbnails: Thumbnails,
}

impl RoomInfoPopup {
    pub fn new(
        ui: &UiContent,
        room: &GuestRoom,
        own_name: &str,
        report_enabled: bool,
        thumbnail: Option<String>,
        text: impl Fn(&str) -> String,
    ) -> Self {
        let mut window = Window::new(ui.room_info.root.clone());
        let group = room.group.as_ref().filter(|g| !g.badge.is_empty());
        window.show("room_owner_region", room.show_owner);
        window.show("room_group_region", group.is_some());
        window.caption("room_name", room.name.clone());
        window.caption("room_desc", room.description.clone());
        window.caption("owner_name", room.owner_name.clone());
        window.caption("group_name", group.map(|g| g.name.clone()).unwrap_or_default());
        window.show("settings_container", room.owner_name == own_name);
        window.show("report_container", report_enabled && room.owner_name != own_name);
        window.show("event_info", room.ad.as_ref().is_some_and(|a| a.expires_in_min > 0));
        window.show("room_group_badge", false);
        for name in GROUP_MODE {
            window.show(name, false);
        }
        for (name, asset) in [(THUMBNAIL_NODE, DEFAULT_THUMBNAIL), ("favorite_icon", FAVOURITE_NO), ("home_icon", HOME_NO)] {
            if let Some(n) = window.node_mut(name) {
                n.vars.insert("asset_uri".into(), asset.into());
            }
        }
        let properties = [
            (text("navigator.roompopup.property.trading"), text(trading_key(room.trade_mode))),
            (text("navigator.roompopup.property.max_users"), room.max_users.to_string()),
        ];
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
        if let Some(url) = thumbnail {
            thumbnails.want(THUMBNAIL_NODE.into(), None, url);
        }
        Self { window, room_id: room.id, room_name: room.name.clone(), owner_id: room.owner_id, hide_in_ms: HIDE_DELAY_MS, thumbnails }
    }

    pub fn resolve_thumbnail(&mut self, assets: &mut AssetStore, ui: &UiContent) {
        self.thumbnails.resolve(&mut self.window, assets, ui);
    }

    pub fn show(&mut self, anchor: Option<(i32, i32)>, ui: &UiContent, state: &mut crate::host::State) {
        if let Some(anchor) = anchor {
            self.place(anchor, (state.screen.width as i32, state.screen.height as i32));
        }
        crate::windows::autosize(&mut self.window, ui, &mut state.text);
        state.ui.activate(self.window.id());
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
