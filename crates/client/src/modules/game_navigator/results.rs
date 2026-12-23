use proto::messages::{BlockAction, DoorMode, GuestRoom, ResultBlock, SearchResults, ViewMode};
use ui::layout::Node;
use ui::param::{H_CENTER, H_MOVE, H_STRETCH};

use super::thumbnails::{Badge, Picture, Tiles};
use crate::imaging::room_thumbnail::ThumbnailSource;

const ROW_HEIGHT: i32 = 20;
const BACKGROUND_CHROME: i32 = 12;
const ODD_ROW_TINT: u32 = 0x8F9FFF;
const DEFAULT_FILL: u32 = 0xFFFFFF;
const TILES_PER_CONTAINER: usize = 3;
const OFFICIAL_VIEW: &str = "official_view";
const HOTEL_VIEW: &str = "hotel_view";
const HOT_ROOMS: &str = "hot";
const POPULAR_ROOMS: &str = "popular";
const ROW_PREFIX: &str = "room_";
const PLACEHOLDER: &str = "room_pic_placeholder";
const TILE_BADGE: &str = "room_group_badge";
const OPEN_BOTTOM_PADDING: i32 = 5;
const CORNER_RADIUS: &str = "2";
const SPACER: &str = "category_spacer";
const STRETCHED: [&str; 2] = ["category_content_background", "go_to_room_region"];
const AT_THE_RIGHT: [&str; 4] = ["category_controls_itemlist", "info_popup_click_region", "doormode_icon", "grouphome_icon"];

fn reserve_bottom(node: &mut Node, bottom: i32) {
    node.children.push(Node { name: SPACER.into(), rect: ui::skin::Rect::new(0, bottom - 1, 1, 1), ..Node::default() });
}

fn follow_width(node: &mut Node) {
    let row = node.name.strip_prefix(ROW_PREFIX).is_some_and(|id| id.parse::<i32>().is_ok());
    let motion = if row || STRETCHED.contains(&&*node.name) {
        Some(H_STRETCH)
    } else {
        AT_THE_RIGHT.contains(&&*node.name).then_some(H_MOVE)
    };
    if let Some(motion) = motion {
        node.params = node.params & !H_CENTER | motion;
    }
    node.children.iter_mut().for_each(follow_width);
}

fn fit_collapsed(node: &mut Node, width: i32) {
    node.resize(width, node.rect.h);
    round_background(node, "category_header");
}

fn round_background(node: &mut Node, name: &str) {
    let Some(target) = node.find_mut(name) else { return };
    target.kind = "shape".into();
    target.background = false;
    target.color = Some(DEFAULT_FILL);
    target.vars.insert("shape".into(), "round_rectangle".into());
    target.vars.insert("radius".into(), CORNER_RADIUS.into());
}

pub struct ResultTemplates {
    pub category: Node,
    pub collapsed: Node,
    pub row: Node,
    pub tile_container: Node,
    pub tile: Node,
    pub no_results: Node,
    pub width: i32,
}

pub struct Rendering<'a> {
    pub search_code: &'a str,
    pub thumbnails_allowed: bool,
    pub source: &'a ThumbnailSource,
}

impl Rendering<'_> {
    fn event_view(&self) -> bool {
        matches!(self.search_code, "roomads_view" | "new_ads") || self.search_code.starts_with("eventcategory__")
    }

    fn name_of<'r>(&self, room: &'r GuestRoom) -> &'r str {
        let event = room.ad.as_ref().map(|ad| ad.name.as_str()).filter(|name| self.event_view() && !name.trim().is_empty());
        event.unwrap_or(&room.name)
    }

    pub fn mode(&self, block: &ResultBlock) -> ViewMode {
        if !self.thumbnails_allowed && self.search_code != OFFICIAL_VIEW { ViewMode::Rows } else { block.view }
    }
}

pub fn usercount_color(users: i32, max: i32) -> u32 {
    let pct = if max > 0 { 100 * users / max } else { 0 };
    match (pct, users) {
        (92.., _) => 0xC2332C,
        (50.., _) => 0xFFB11B,
        (_, 1..) => 0x63B162,
        _ => 0xCBCAC1,
    }
}

fn modulated_background(tint: u32, base: u32) -> u32 {
    let channel = |shift: u32| {
        let b = ((base >> shift) & 0xFF) as f64 / 255.0;
        let t = ((tint >> shift) & 0xFF) as f64 / 255.0;
        b * (t * 1.5).min(1.0) * 255.0
    };
    ((channel(16) as u32) << 16) + ((channel(8) as u32) << 8) + channel(0) as u32
}

fn door_icon(door: DoorMode) -> &'static str {
    match door {
        DoorMode::Doorbell => "newnavigator_doormode_doorbell_small",
        DoorMode::Password => "newnavigator_doormode_password_small",
        DoorMode::Invisible => "newnavigator_doormode_invisible_small",
        _ => "",
    }
}

fn set_minimized(collapsed: &mut Vec<String>, code: &str, minimized: bool) {
    collapsed.retain(|c| c != code);
    if minimized {
        collapsed.push(code.to_string());
    }
}

pub fn apply_hotel_view_defaults(results: &SearchResults, collapsed: &mut Vec<String>) {
    if results.code != HOTEL_VIEW {
        return;
    }
    let has = |code: &str| results.blocks.iter().any(|b| b.code == code);
    let hot = has(HOT_ROOMS);
    set_minimized(collapsed, HOT_ROOMS, !hot);
    if has(POPULAR_ROOMS) {
        set_minimized(collapsed, POPULAR_ROOMS, hot);
    }
}

pub fn is_open(results: &SearchResults, block: &ResultBlock, collapsed: &[String]) -> bool {
    (!collapsed.contains(&block.code) || results.blocks.len() == 1) && !block.force_closed
}

impl ResultTemplates {
    fn common(&self, entry: &mut Node, room: &GuestRoom, r: &Rendering) {
        entry.name = format!("{ROW_PREFIX}{}", room.id).into();
        if let Some(n) = entry.find_mut("room_name") {
            n.caption = r.name_of(room).to_owned();
        }
        if let Some(n) = entry.find_mut("room_usercount") {
            n.caption = room.users.to_string();
        }
        if let Some(n) = entry.find_mut("room_info_usercount_border") {
            n.color = Some(usercount_color(room.users, room.max_users));
        }
        if let Some(n) = entry.find_mut("doormode_icon") {
            let icon = door_icon(room.door);
            n.visible = !icon.is_empty();
            n.vars.insert("asset_uri".into(), icon.into());
        }
    }

    fn row(&self, room: &GuestRoom, tint: Option<u32>, r: &Rendering) -> Node {
        let mut row = self.row.clone();
        if let Some(tint) = tint {
            row.color = Some(modulated_background(tint, row.color.unwrap_or(DEFAULT_FILL)));
        }
        self.common(&mut row, room, r);
        if let Some(n) = row.find_mut("grouphome_icon") {
            n.visible = room.group.as_ref().is_some_and(|g| !g.badge.is_empty());
        }
        row
    }

    fn tile(&self, block: usize, room: &GuestRoom, r: &Rendering, tiles: &mut Tiles) -> Node {
        let mut tile = self.tile.clone();
        self.common(&mut tile, room, r);
        let picture = format!("{PLACEHOLDER}_{block}_{}", room.id);
        if let Some(node) = tile.find_mut(PLACEHOLDER) {
            node.name = picture.as_str().into();
        }
        let group = room.group.as_ref().filter(|group| !group.badge.is_empty());
        let badge = group.map(|group| Badge { node: format!("{TILE_BADGE}_{block}_{}", room.id), code: group.badge.clone() });
        if let (Some(node), Some(badge)) = (tile.find_mut(TILE_BADGE), &badge) {
            node.name = badge.node.as_str().into();
            node.visible = true;
        }
        tiles.want(block, Picture { node: picture, url: r.source.tile(room) }, badge);
        tile
    }

    fn entries(&self, index: usize, block: &ResultBlock, mode: ViewMode, r: &Rendering, tiles: &mut Tiles) -> Vec<Node> {
        match mode {
            ViewMode::Rows => {
                block.rooms.iter().enumerate().map(|(i, room)| self.row(room, i.is_multiple_of(2).then_some(ODD_ROW_TINT), r)).collect()
            }
            ViewMode::Tiles => block
                .rooms
                .chunks(TILES_PER_CONTAINER)
                .map(|chunk| {
                    let mut container = self.tile_container.clone();
                    container.children = chunk.iter().map(|room| self.tile(index, room, r, tiles)).collect();
                    container
                })
                .collect(),
        }
    }

    pub fn block(&self, index: usize, block: &ResultBlock, open: bool, title: String, r: &Rendering, tiles: &mut Tiles) -> Node {
        let mut node = if open { self.category.clone() } else { self.collapsed.clone() };
        node.name = format!("block_{index}").into();
        if let Some(n) = node.find_mut("category_name") {
            n.caption = title;
        }
        let mode = r.mode(block);
        let toggles = r.thumbnails_allowed && open;
        for (name, visible) in [
            ("category_back", block.action == BlockAction::Back),
            ("category_collapse", block.action != BlockAction::Back),
            ("category_show_more", block.action == BlockAction::ShowMore),
            ("category_add_quick_link", !r.search_code.contains(OFFICIAL_VIEW)),
            ("category_toggle_tiles", toggles && mode == ViewMode::Rows),
            ("category_toggle_rows", toggles && mode == ViewMode::Tiles),
        ] {
            if let Some(n) = node.find_mut(name) {
                n.visible = visible;
            }
        }
        if !open {
            fit_collapsed(&mut node, self.width);
            follow_width(&mut node);
            return node;
        }
        let entries = self.entries(index, block, mode, r, tiles);
        let slots = block.rooms.len() as i32 + 1;
        if let Some(content) = node.find_mut("category_content") {
            content.children = entries;
            if mode == ViewMode::Rows {
                content.vars.insert("spacing".into(), "0".into());
            }
        }
        let background_h = BACKGROUND_CHROME + OPEN_BOTTOM_PADDING + ROW_HEIGHT * slots;
        node.resize(self.width, background_h);
        if let Some(background) = node.find_mut("category_content_background") {
            let w = background.rect.w;
            background.resize(w, background_h);
            reserve_bottom(background, background_h);
        }
        if let Some(header) = node.find_mut("category_header") {
            header.background = false;
        }
        round_background(&mut node, "category_content_background");
        if mode == ViewMode::Rows {
            follow_width(&mut node);
        }
        node
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collapsed_categories_take_the_list_width_and_a_rounded_header() {
        let header = Node { name: "category_header".into(), rect: ui::skin::Rect::new(0, 0, 387, 26), background: true, ..Node::default() };
        let mut node = Node { rect: ui::skin::Rect::new(0, 0, 387, 26), children: vec![header], ..Node::default() };
        fit_collapsed(&mut node, 390);
        assert_eq!((node.rect.w, node.rect.h), (390, 26));
        let header = node.find("category_header").unwrap();
        assert_eq!(header.rect.h, 26);
        assert_eq!((&*header.kind, header.background, header.var("shape")), ("shape", false, Some("round_rectangle")));
    }

    fn results(code: &str, blocks: &[&str]) -> SearchResults {
        let block = |c: &&str| ResultBlock {
            code: c.to_string(),
            text: String::new(),
            action: BlockAction::None,
            force_closed: false,
            view: ViewMode::Tiles,
            rooms: Vec::new(),
        };
        SearchResults { code: code.into(), filter: String::new(), blocks: blocks.iter().map(block).collect() }
    }

    #[test]
    fn usercount_colors_and_row_tint_follow_the_reference() {
        assert_eq!(usercount_color(24, 25), 0xC2332C);
        assert_eq!(usercount_color(13, 25), 0xFFB11B);
        assert_eq!(usercount_color(1, 25), 0x63B162);
        assert_eq!(usercount_color(0, 25), 0xCBCAC1);
        assert_eq!(modulated_background(ODD_ROW_TINT, DEFAULT_FILL), 0xD6EEFF);
    }

    #[test]
    fn hotel_view_opens_hot_rooms_before_popular_ones() {
        let mut collapsed = vec!["hot".to_string()];
        apply_hotel_view_defaults(&results("hotel_view", &["hot", "popular"]), &mut collapsed);
        assert_eq!(collapsed, vec!["popular".to_string()]);
        apply_hotel_view_defaults(&results("hotel_view", &["popular"]), &mut collapsed);
        assert_eq!(collapsed, vec!["hot".to_string()]);
        apply_hotel_view_defaults(&results("myworld_view", &["hot"]), &mut collapsed);
        assert_eq!(collapsed, vec!["hot".to_string()]);
    }

    fn group_room() -> GuestRoom {
        let mut data = Vec::new();
        let mut w = proto::wire::Writer::begin(&mut data, 0);
        w.int(7).str("Room").int(1).str("Owner").int(0).int(0).int(10).str("").int(0).int(0).int(0).int(0).int(0);
        w.int(2).int(4).str("Group").str("b0101");
        w.finish();
        GuestRoom::parse(&mut proto::wire::Reader::new(&data[6..])).unwrap()
    }

    #[test]
    fn a_room_without_an_event_keeps_its_name_among_the_events() {
        let source = ThumbnailSource::default();
        let among = |search_code| Rendering { search_code, thumbnails_allowed: true, source: &source };
        let mut room = group_room();
        assert_eq!(among("roomads_view").name_of(&room), "Room");
        let event = |name: &str| Some(proto::messages::RoomAd { name: name.into(), description: String::new(), expires_in_min: 5 });
        room.ad = event("Party");
        assert_eq!((among("roomads_view").name_of(&room), among(HOTEL_VIEW).name_of(&room)), ("Party", "Room"));
        room.ad = event(" ");
        assert_eq!(among("roomads_view").name_of(&room), "Room");
    }

    #[test]
    fn tiles_of_group_rooms_show_their_badge() {
        let named = |name: &str, visible: bool| Node { name: name.into(), visible, ..Node::default() };
        let templates = ResultTemplates {
            category: Node::default(),
            collapsed: Node::default(),
            row: Node::default(),
            tile_container: Node::default(),
            tile: Node { children: vec![named(PLACEHOLDER, true), named(TILE_BADGE, false)], ..Node::default() },
            no_results: Node::default(),
            width: 0,
        };
        let mut room = group_room();
        let source = ThumbnailSource::default();
        let rendering = Rendering { search_code: HOTEL_VIEW, thumbnails_allowed: true, source: &source };
        let mut tiles = Tiles::default();
        let tile = templates.tile(3, &room, &rendering, &mut tiles);
        assert!(tile.find("room_group_badge_3_7").is_some_and(|badge| badge.visible));
        assert!(tile.find("room_pic_placeholder_3_7").is_some());
        room.group = None;
        assert!(templates.tile(3, &room, &rendering, &mut tiles).find(TILE_BADGE).is_some_and(|badge| !badge.visible));
    }

    #[test]
    fn tiles_need_the_camera_perk_outside_the_official_view() {
        let source = ThumbnailSource::default();
        let block = &results("hotel_view", &["popular"]).blocks[0];
        let rendering = |code, allowed| Rendering { search_code: code, thumbnails_allowed: allowed, source: &source };
        assert_eq!(rendering("hotel_view", false).mode(block), ViewMode::Rows);
        assert_eq!(rendering("official_view", false).mode(block), ViewMode::Tiles);
        assert_eq!(rendering("hotel_view", true).mode(block), ViewMode::Tiles);
        assert!(rendering("roomads_view", true).event_view());
        assert!(rendering("eventcategory__1", true).event_view());
    }
}
