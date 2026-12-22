use super::by_room;
use super::collectibles::{COUNT_INPUT, OFFER_BUTTON};
use super::furni_info::RentPeriod;
use super::model::Overlay;
use super::pages::{PAGE_PREFIX, PAGES, Pages};
use crate::imaging::item_overlay::{self, Mark, Overlays, Shine};
use crate::session::rent::RentRequest;
use std::sync::Arc;

use proto::messages::StuffData;
use ui::layout::Node;
use ui::skin::{Rect, State};
use ui::window::Window;

const CONTENT: &str = "contentArea";
const ALWAYS_SHOWN_TABS: [&str; 3] = ["furni", "pets", "badges"];
const HIDDEN_TABS: [&str; 3] = ["furni_by_room", "collectibles", "rentables"];
pub const TOKEN_PREFIX: &str = "token_";
const CATEGORIES: [&str; 6] = ["furni", "furni_by_room", "collectibles", "pets", "bots", "badges"];
pub const NEXT_ITEM: &str = "nextItemButton";
pub const VIEW_ITEM: &str = "viewItemButton";
pub const PLACE_BUTTON: &str = "placeinroom_btn";
pub const GOTO_ROOM: &str = "goto_room_btn";
pub const USE_BUTTON: &str = "use_btn";
pub const EXTEND_RENT: &str = "extendrent_btn";
pub const BUY_RENTED: &str = "buyrenteditem_btn";
const HIDDEN: [&str; 11] = [
    GOTO_ROOM,
    "offertotrade_cnt",
    "offertotrade_btn",
    USE_BUTTON,
    EXTEND_RENT,
    BUY_RENTED,
    NEXT_ITEM,
    VIEW_ITEM,
    "rarity_item_overlay_widget",
    "unique_limited_item_overlay_widget",
    "items.shown",
];
const THUMB_HIDDEN: [&str; 8] = [
    "unique_item_background_bitmap",
    "chest_background_bitmap",
    "badge",
    "recyclable_container",
    "unique_item_overlay_container",
    "chest_overlay_container",
    "rarity_item_overlay_container",
    "rent_state",
];
pub const THUMB_NORMAL: u32 = 0xCCCCCC;
pub const THUMB_UNSEEN: u32 = 0x9CCB65;
pub const PREVIEW_SLOT: &str = "furni_preview";
const THUMB_BLEND_NOT_AVAILABLE: f32 = 0.2;
const FILTER_INPUT: &str = "filter";
const CLEAR_FILTER: &str = "clear_filter_button";
pub const PET_PREFIX: &str = "pet_";
pub const BOT_PREFIX: &str = "bot_";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Loading,
    Empty,
    Content,
}

pub struct Thumb {
    pub name: String,
    pub slot: String,
    pub count: Option<i32>,
    pub selected: bool,
    pub recyclable: bool,
    pub unseen: bool,
    pub overlay: Option<Overlay>,
    pub rent: Option<RentPeriod>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Furni,
    Rooms,
    Collectibles,
    Pets,
    Bots,
    Badges,
}

impl Category {
    pub const ALL: [Self; 6] = [Self::Furni, Self::Rooms, Self::Collectibles, Self::Pets, Self::Bots, Self::Badges];

    pub fn name(self) -> &'static str {
        match self {
            Self::Furni => "furni",
            Self::Rooms => "furni_by_room",
            Self::Collectibles => "collectibles",
            Self::Pets => "pets",
            Self::Bots => "bots",
            Self::Badges => "badges",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.name() == name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    FurniMain,
    FurniType,
    FurniSort,
    RoomOwner,
    PetType,
    PetLocation,
    PetRarity,
    TokenKind,
    BadgeKind,
    BadgeRarity,
}

impl Menu {
    const ALL: [Self; 10] = [
        Self::FurniMain,
        Self::FurniType,
        Self::FurniSort,
        Self::RoomOwner,
        Self::PetType,
        Self::PetLocation,
        Self::PetRarity,
        Self::TokenKind,
        Self::BadgeKind,
        Self::BadgeRarity,
    ];

    pub fn category(self) -> Category {
        match self {
            Self::FurniMain | Self::FurniType | Self::FurniSort => Category::Furni,
            Self::RoomOwner => Category::Rooms,
            Self::PetType | Self::PetLocation | Self::PetRarity => Category::Pets,
            Self::TokenKind => Category::Collectibles,
            Self::BadgeKind | Self::BadgeRarity => Category::Badges,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::FurniMain | Self::PetType | Self::TokenKind | Self::BadgeKind => "filter.options",
            Self::FurniType => "placement.options",
            Self::FurniSort => "sort.options",
            Self::RoomOwner => by_room::OWNERSHIP,
            Self::PetLocation => "filter.location",
            Self::PetRarity | Self::BadgeRarity => "filter.rarity",
        }
    }

    fn path(self) -> [&'static str; 3] {
        [CONTENT, self.category().name(), self.name()]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Click {
    Close,
    OpenShop,
    TitleBar,
    Tab(Category),
    Menu(Menu),
    Filter(Category),
    ClearFilter(Category),
    Place,
    Sell,
    Rent(RentRequest),
    GoToItem,
    Select(usize),
    Page(usize),
    Room(by_room::RoomClick),
    Token(usize),
    TokenPage(usize),
    OfferTokens,
    TokenCount,
    Preview,
    Badge(String),
    BadgePage(usize),
    WearBadge,
    Pet(i32),
    PetPlace,
    PetPreview,
    PetHoliday,
    Bot(i32),
    BotPlace,
    BotPreview,
    NextItem,
    ViewItem,
    Use,
}

pub(super) fn has(path: &[String], name: &str) -> bool {
    path.iter().any(|p| p == name)
}

fn id_after(path: &[String], prefix: &str) -> Option<i32> {
    path.iter().find_map(|p| p.strip_prefix(prefix).and_then(|i| i.parse().ok()))
}

pub fn classify(path: &[String]) -> Option<Click> {
    if has(path, "header_button_close") {
        return Some(Click::Close);
    }
    if has(path, "open_catalog_btn") {
        return Some(Click::OpenShop);
    }
    if path.last().is_some_and(|name| name == "titlebar") {
        return Some(Click::TitleBar);
    }
    let Some(tab) = path.iter().skip_while(|p| *p != CONTENT).nth(1) else {
        return Category::ALL.into_iter().find(|c| has(path, c.name())).map(Click::Tab);
    };
    let category = Category::from_name(tab)?;
    if let Some(menu) = Menu::ALL.into_iter().find(|m| m.category() == category && has(path, m.name())) {
        return Some(Click::Menu(menu));
    }
    if has(path, CLEAR_FILTER) {
        return Some(Click::ClearFilter(category));
    }
    if has(path, FILTER_INPUT) {
        return Some(Click::Filter(category));
    }
    match category {
        Category::Furni => {
            if has(path, "furni_preview_region") {
                return Some(Click::Preview);
            }
            if has(path, PLACE_BUTTON) {
                return Some(Click::Place);
            }
            if has(path, GOTO_ROOM) {
                return Some(Click::GoToItem);
            }
            if has(path, EXTEND_RENT) {
                return Some(Click::Rent(RentRequest::Extend));
            }
            if has(path, BUY_RENTED) {
                return Some(Click::Rent(RentRequest::Buyout));
            }
            if has(path, "sell_btn") {
                return Some(Click::Sell);
            }
            if has(path, USE_BUTTON) {
                return Some(Click::Use);
            }
            if has(path, NEXT_ITEM) {
                return Some(Click::NextItem);
            }
            if has(path, VIEW_ITEM) {
                return Some(Click::ViewItem);
            }
            if let Some(page) = path.iter().find_map(|p| p.strip_prefix(PAGE_PREFIX)?.parse().ok()) {
                return Some(Click::Page(page));
            }
            path.iter().find_map(|p| p.strip_prefix("thumb_").and_then(|i| i.parse().ok())).map(Click::Select)
        }
        Category::Rooms => by_room::classify(path),
        Category::Collectibles => {
            if has(path, OFFER_BUTTON) {
                return Some(Click::OfferTokens);
            }
            if has(path, COUNT_INPUT) {
                return Some(Click::TokenCount);
            }
            if let Some(page) = path.iter().find_map(|p| p.strip_prefix(PAGE_PREFIX)?.parse().ok()) {
                return Some(Click::TokenPage(page));
            }
            path.iter().find_map(|p| p.strip_prefix(TOKEN_PREFIX)?.parse().ok()).map(Click::Token)
        }
        Category::Pets => {
            if has(path, "place_button") {
                return Some(Click::PetPlace);
            }
            if has(path, "retire_pet_button") {
                return Some(Click::PetHoliday);
            }
            if has(path, "preview_image") {
                return Some(Click::PetPreview);
            }
            id_after(path, PET_PREFIX).map(Click::Pet)
        }
        Category::Bots => {
            if has(path, "place_button") {
                return Some(Click::BotPlace);
            }
            if has(path, "preview_image") {
                return Some(Click::BotPreview);
            }
            id_after(path, BOT_PREFIX).map(Click::Bot)
        }
        Category::Badges => {
            if has(path, "wearBadge_button") {
                return Some(Click::WearBadge);
            }
            if let Some(page) = path.iter().find_map(|p| p.strip_prefix(PAGE_PREFIX)?.parse().ok()) {
                return Some(Click::BadgePage(page));
            }
            path.iter().find_map(|p| p.strip_prefix(super::badges_view::BADGE_PREFIX)).map(|c| Click::Badge(c.to_string()))
        }
    }
}

const THUMB_PREFIX: &str = "thumb_";

pub fn thumb_name(index: usize) -> String {
    format!("{THUMB_PREFIX}{index}")
}

pub fn icon_slot(index: usize) -> String {
    format!("icon_{index}")
}

pub struct InventoryView {
    pub window: Window,
    pub(super) thumb: Node,
    page: Node,
    chest: Node,
    overlays: Arc<Overlays>,
    shine: Shine,
    subject: Option<PreviewSubject>,
}

impl InventoryView {
    pub fn new(root: Node, mut thumb: Node, chest: Node, overlays: Arc<Overlays>, bots: bool) -> Self {
        for name in THUMB_HIDDEN {
            if let Some(n) = thumb.find_mut(name) {
                n.visible = false;
            }
        }
        let mut window = Window::new(root);
        for name in HIDDEN_TABS.iter().chain(HIDDEN.iter()) {
            window.show(name, false);
        }
        if let Some(node) = window.node_mut("furni_preview_widget") {
            node.kind = "bitmap".into();
            node.name = PREVIEW_SLOT.into();
            node.clipping = true;
        }
        for name in ALWAYS_SHOWN_TABS {
            window.show(name, true);
        }
        window.show(Category::Bots.name(), bots);
        for category in [Category::Furni, Category::Collectibles, Category::Pets, Category::Bots] {
            if let Some(list) = window.node_at_mut(&[CONTENT, category.name(), PAGES]) {
                list.visible = false;
            }
        }
        let mut view = Self { window, thumb, page: Node::default(), chest, overlays, shine: Shine::default(), subject: None };
        let list = view.pages_mut(Category::Furni).filter(|list| !list.children.is_empty());
        view.page = list.map(|list| list.children.remove(0)).unwrap_or_default();
        view.show_category(Category::Furni);
        view.prepare_badges();
        view.set_phase(Phase::Loading);
        view
    }

    pub fn amend(&mut self, category: Category, name: &str, change: impl FnOnce(&mut Node)) {
        self.window.amend(&[CONTENT, category.name(), name], change);
    }

    pub fn tab_node_mut(&mut self, category: Category, name: &str) -> Option<&mut Node> {
        self.window.node_at_mut(&[CONTENT, category.name(), name])
    }

    pub fn tab_rect(&self, category: Category, name: &str) -> Option<Rect> {
        self.window.rect_at(&[CONTENT, category.name(), name])
    }

    pub fn visible_thumbs(&self, category: Category, grid: &str, out: &mut Vec<usize>) {
        self.visible_ids(category, grid, THUMB_PREFIX, out);
    }

    pub fn visible_ids<T: std::str::FromStr>(&self, category: Category, grid: &str, prefix: &str, out: &mut Vec<T>) {
        fn walk<T: std::str::FromStr>(node: &Node, origin: (i32, i32), clip: Rect, prefix: &str, out: &mut Vec<T>) {
            let r = Rect::new(origin.0 + node.rect.x, origin.1 + node.rect.y, node.rect.w, node.rect.h);
            if let Some(id) = node.name.strip_prefix(prefix).and_then(|n| n.parse().ok()) {
                let seen = clip.intersect(r);
                if seen.w > 0 && seen.h > 0 {
                    out.push(id);
                }
                return;
            }
            for child in node.children.iter().filter(|c| c.visible) {
                walk(child, (r.x, r.y), clip, prefix, out);
            }
        }
        out.clear();
        let Some(clip) = self.tab_rect(category, grid) else { return };
        walk(&self.window.root, self.window.origin, clip, prefix, out);
    }

    pub fn show_in(&mut self, category: Category, name: &str, visible: bool) {
        self.amend(category, name, |node| node.visible = visible);
    }

    pub fn show_category(&mut self, category: Category) {
        for c in Category::ALL {
            self.window.select(c.name(), c == category);
        }
        if let Some(area) = self.window.node_mut(CONTENT) {
            for child in &mut area.children {
                child.visible = &*child.name == category.name() || !CATEGORIES.contains(&&*child.name);
            }
        }
        self.window.arrange();
    }

    pub fn set_phase(&mut self, phase: Phase) {
        self.window.show("loading_container", phase == Phase::Loading);
        self.window.show("empty_container", phase == Phase::Empty);
        self.window.arrange();
    }

    pub fn set_content(&mut self, category: Category, names: &[&str], shown: bool) {
        for name in names {
            self.show_in(category, name, shown);
        }
    }

    pub fn menu(&self, menu: Menu) -> Option<&Node> {
        self.window.node_at(&menu.path())
    }

    pub fn menu_rect(&self, menu: Menu) -> Option<Rect> {
        self.window.rect_at(&menu.path())
    }

    pub fn menu_enabled(&self, menu: Menu) -> bool {
        self.menu(menu).is_some_and(|m| m.state != State::Disabled)
    }

    pub fn populate(&mut self, menu: Menu, items: Vec<String>, selection: usize) {
        if let Some(node) = self.window.node_at_mut(&menu.path()) {
            ui::dropmenu::populate(node, items);
            ui::dropmenu::select(node, selection);
        }
    }

    pub fn select(&mut self, menu: Menu, selection: usize) -> bool {
        self.window.node_at_mut(&menu.path()).is_some_and(|n| ui::dropmenu::select(n, selection))
    }

    pub fn enable_menu(&mut self, menu: Menu, enabled: bool) {
        if let Some(node) = self.window.node_at_mut(&menu.path()) {
            node.state = if enabled { State::Default } else { State::Disabled };
        }
    }

    pub fn set_filter_text(&mut self, category: Category, text: &str, focused: bool) {
        self.amend(category, FILTER_INPUT, |input| {
            input.caption = text.to_string();
            input.vars.insert("caret".into(), if focused { "true" } else { "false" }.into());
        });
        self.show_in(category, CLEAR_FILTER, !text.is_empty());
    }

    pub fn thumb_node(&self, thumb: &Thumb) -> Node {
        let mut node = self.thumb.clone();
        node.name = thumb.name.clone().into();
        if let Some(border) = node.children.iter_mut().find(|c| &*c.kind == "border") {
            border.color = Some(if thumb.unseen { THUMB_UNSEEN } else { THUMB_NORMAL });
        }
        if let Some(bitmap) = node.find_mut("bitmap") {
            bitmap.name = thumb.slot.clone().into();
            bitmap.blend = if thumb.count.is_some_and(|c| c <= 0) { THUMB_BLEND_NOT_AVAILABLE } else { 1.0 };
        }
        if let Some(n) = node.find_mut("number_container") {
            n.visible = thumb.count.is_some_and(|c| c >= 2);
        }
        if let Some(n) = node.find_mut("number") {
            n.caption = thumb.count.map(|c| c.to_string()).unwrap_or_default();
        }
        if let Some(n) = node.find_mut("outline") {
            n.visible = thumb.selected;
        }
        if let Some(n) = node.find_mut("recyclable_container") {
            n.visible = thumb.recyclable;
        }
        if let (Some(period), Some(state)) = (thumb.rent, node.find_mut("rent_state")) {
            state.visible = true;
            state.vars.insert("asset_uri".into(), period.asset().into());
        }
        if let Some(overlay) = thumb.overlay {
            self.add_overlay(&mut node, overlay);
        }
        node
    }

    fn add_overlay(&self, thumb: &mut Node, overlay: Overlay) {
        let (color, contents) = match overlay {
            Overlay::Item(mark @ Mark::Rarity(_)) => return self.overlays.mark_named(thumb, "rarity_item_overlay_container", Some(mark)),
            Overlay::Item(mark) => {
                if let Some(background) = thumb.find_mut("unique_item_background_bitmap") {
                    background.visible = true;
                }
                return self.overlays.mark_named(thumb, "unique_item_overlay_container", Some(mark));
            }
            Overlay::FurniChest(contents) => ("brown", contents),
            Overlay::CoinsChest(contents) => ("gold", contents),
        };
        if let Some(background) = thumb.find_mut("chest_background_bitmap") {
            background.visible = true;
            background.vars.insert("asset_uri".into(), format!("chest_overlay_{color}_background").into());
        }
        if let Some(widget) = thumb.find_mut("chest_overlay_container") {
            item_overlay::chest(widget, &self.chest, color, contents);
        }
    }

    pub fn shrink(&mut self) {
        let root = &mut *self.window.root;
        root.resize(root.rect.w, root.height_limits.0.max(1));
        self.window.arrange();
    }

    pub fn animate(&mut self, now_ms: f64) {
        self.shine.animate(now_ms, Some(&mut self.window.root));
    }

    pub fn mark_preview(&mut self, data: &StuffData) {
        let overlays = self.overlays.clone();
        for (name, mark) in [("unique_limited_item_overlay_widget", Mark::limited(data)), ("rarity_item_overlay_widget", Mark::rarity(data))] {
            if let Some(widget) = self.tab_node_mut(Category::Furni, name) {
                overlays.mark(widget, mark);
            }
        }
    }

    fn pages_mut(&mut self, category: Category) -> Option<&mut Node> {
        self.window.node_at_mut(&[CONTENT, category.name()])?.find_mut(PAGES)
    }

    pub fn set_pages(&mut self, category: Category, pages: Pages, hovered: Option<usize>) {
        let template = std::mem::take(&mut self.page);
        if let Some(list) = self.pages_mut(category) {
            pages.fill(list, &template, hovered);
        }
        self.page = template;
    }

    pub fn mark_pages(&mut self, category: Category, pages: Pages, hovered: Option<usize>) {
        if let Some(list) = self.pages_mut(category) {
            pages.mark(list, hovered);
        }
    }

    pub fn scroll_to_top(&mut self, category: Category, grid: &str) {
        if let Some(grid) = self.tab_node_mut(category, grid).and_then(|g| g.find_tag_mut("_ITEMGRID")) {
            grid.scroll = 0;
        }
    }

    pub fn set_grid(&mut self, category: Category, grid: &str, thumbs: &[Thumb]) {
        let nodes: Vec<Node> = thumbs.iter().map(|t| self.thumb_node(t)).collect();
        if let Some(grid) = self.tab_node_mut(category, grid).and_then(|g| g.find_tag_mut("_ITEMGRID")) {
            grid.children = nodes;
        }
        self.window.arrange();
    }

    pub fn set_preview(&mut self, name: String, description: String, subject: PreviewSubject) {
        let shown = |node: &str, text: &str| self.window.root.find(node).is_some_and(|node| node.caption == text);
        if self.subject == Some(subject) && shown("furni_name", &name) && shown("furni_description", &description) {
            return;
        }
        self.subject = Some(subject);
        for button in [NEXT_ITEM, VIEW_ITEM] {
            if let Some(node) = self.tab_node_mut(Category::Furni, button) {
                node.visible = subject == PreviewSubject::Photo;
            }
        }
        self.window.caption("furni_name", name);
        self.window.caption("furni_description", description);
        self.window.arrange();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewSubject {
    Furni,
    Photo,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn clicks_resolve_per_tab() {
        assert_eq!(classify(&path(&["inventoryBase", "tabs", "pets"])), Some(Click::Tab(Category::Pets)));
        let menu = path(&["inventoryBase", CONTENT, "pets", "options_container", "filter.options", "_DROPLIST_REGION"]);
        assert_eq!(classify(&menu), Some(Click::Menu(Menu::PetType)));
        let menu = path(&["inventoryBase", CONTENT, "furni", "options_container", "filter.options", "_DROPLIST_REGION"]);
        assert_eq!(classify(&menu), Some(Click::Menu(Menu::FurniMain)));
        assert_eq!(classify(&path(&[CONTENT, "bots", "grid", "bot_12"])), Some(Click::Bot(12)));
        assert_eq!(classify(&path(&[CONTENT, "pets", "preview_container", "place_button"])), Some(Click::PetPlace));
        assert_eq!(
            classify(&path(&[CONTENT, "furni", "options_container", "b", "clear_filter_button"])),
            Some(Click::ClearFilter(Category::Furni))
        );
    }
}
