use render::Quad;
use ui::layout::{Layout, Node, localize};
use ui::window::Window;

use super::model::{Album, Entry, Naming, PopupMode, SetModel};
use super::progress::ProgressBar;
use crate::activity_points::CurrencyIcons;
use crate::habbicons::store::Revisions;
use crate::habbicons::{ImageKey, Source, Variant, placed_quad, solid_quad};
use crate::host::{Boot, Frame, State};
use crate::localization::Params;
use crate::windows::{WindowPainter, autosize, disable_section};

const ITEMLIST: &str = "_ITEMLIST";
const ITEMGRID: &str = "_ITEMGRID";
const VISIBLE_SLOTS: usize = 20;
const TRAY_BOTTOM_PADDING: i32 = 8;
const POPUP_MARGIN: i32 = 4;
const POPUP_OFFSET: i32 = 2;
const POPUP_IGNORE_MS: f64 = 75.0;
const CLAIM_COLOR: u32 = 106753;
const UNFAVORITE_COLOR: u32 = 7995440;
const FALLBACK_COLOR: u32 = 9408399;
const ROW_IDLE: u32 = 16313302;
const ROW_HOVER: u32 = 16773830;
const ROW_ACTIVE: u32 = 15781766;
const ROW_BORDER_IDLE: u32 = 15920341;
const ROW_BORDER_ACTIVE: u32 = 16777215;
const OWNED_BASE: [u32; 3] = [12833703, 13492146, 13952185];
const OWNED_OUTLINE: [u32; 3] = [10076534, 12376223, 13887677];
const LOCKED_BASE: [u32; 3] = [14735042, 15261385, 15458251];
const LOCKED_OUTLINE: [u32; 3] = [13944493, 15129800, 15392717];
const ROW_PREFIX: &str = "set_row_";
const TILE_PREFIX: &str = "tile_";
const TRAY_PREFIX: &str = "tray_";
const BITMAP_SUFFIX: &str = "_bitmap";
const ROW_ICON_PREFIX: &str = "set_icon_";

#[derive(Debug, Clone)]
pub enum HubAction {
    Info(i32),
    Claim(i32),
    Favorite(i32),
    Unfavorite(i32),
    BuyEntry(Entry),
    BuySet(SetModel),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    AllSets,
    Owned,
    Favourites,
}

impl Tab {
    fn node(self) -> &'static str {
        match self {
            Self::AllSets => "tab_all_sets",
            Self::Owned => "tab_owned",
            Self::Favourites => "tab_favourited",
        }
    }

    fn from_node(name: &str) -> Option<Self> {
        [Self::AllSets, Self::Owned, Self::Favourites].into_iter().find(|t| t.node() == name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TileRef {
    Set(usize),
    Tray(usize, usize),
}

impl TileRef {
    fn name(self) -> String {
        match self {
            Self::Set(i) => format!("{TILE_PREFIX}{i}"),
            Self::Tray(g, i) => format!("{TRAY_PREFIX}{g}_{i}"),
        }
    }

    fn parse(name: &str) -> Option<Self> {
        if let Some(i) = name.strip_prefix(TILE_PREFIX) {
            return i.parse().ok().map(Self::Set);
        }
        let (g, i) = name.strip_prefix(TRAY_PREFIX)?.split_once('_')?;
        Some(Self::Tray(g.parse().ok()?, i.parse().ok()?))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hover {
    Tile(TileRef),
    Row(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Click {
    Close,
    Tab(Tab),
    Row(i32),
    Tile(TileRef),
    PopupAction,
    PopupBuy,
    RewardClaim,
    RewardBuy,
}

fn classify(path: &[String]) -> Option<Click> {
    for name in path.iter().rev() {
        let name = name.as_str();
        let click = match name {
            "header_button_close" => Some(Click::Close),
            "habbicon_popup_action_button" => Some(Click::PopupAction),
            "habbicon_popup_buy_button" => Some(Click::PopupBuy),
            "reward_action_button" => Some(Click::RewardClaim),
            "reward_buy_button" => Some(Click::RewardBuy),
            _ => Tab::from_node(name)
                .map(Click::Tab)
                .or_else(|| TileRef::parse(name).map(Click::Tile))
                .or_else(|| name.strip_prefix(ROW_PREFIX).and_then(|id| id.parse().ok()).map(Click::Row)),
        };
        if click.is_some() {
            return click;
        }
    }
    None
}

fn hover_of(path: &[String]) -> Option<Hover> {
    path.iter().rev().find_map(|n| {
        TileRef::parse(n).map(Hover::Tile).or_else(|| n.strip_prefix(ROW_PREFIX).and_then(|id| id.parse().ok()).map(Hover::Row))
    })
}

fn rename_bitmap(node: &mut Node, child: &str, name: String) {
    if let Some(bitmap) = node.find_mut(child) {
        bitmap.name = name.into();
    }
}

struct Templates {
    tile: Node,
    empty: Node,
    row: Node,
    group: Node,
    tray_tile: Node,
}

struct Popup {
    tile: Option<TileRef>,
    ignore_until: f64,
}

pub struct HubView {
    pub window: Window,
    templates: Templates,
    album: Album,
    tab: Tab,
    initial_tab: bool,
    selected: Option<i32>,
    active: Option<TileRef>,
    hovered: Option<Hover>,
    popup: Popup,
    header_bar: ProgressBar,
    page_bar: ProgressBar,
    row_bars: Vec<(i32, ProgressBar)>,
    seen: Option<(Revisions, u32)>,
    open: bool,
    placed: bool,
    drag: Option<(i32, i32)>,
    slots: Vec<(String, Vec<Quad>)>,
    group_base: (i32, i32),
}

fn find_list<'a>(root: &'a mut Node, name: &str, tag: &str) -> Option<&'a mut Node> {
    let node = root.find_mut(name)?;
    if node.find_tag(tag).is_some() { node.find_tag_mut(tag) } else { Some(node) }
}

impl HubView {
    pub fn new(layout: &Layout) -> Self {
        let mut root = layout.root.clone();
        let tile = root.take("tile_template").unwrap_or_default();
        let empty = root.take("empty_tile_template").unwrap_or_default();
        let row = root.take("set_row_template").unwrap_or_default();
        let mut group = root.take("tray_group_template").unwrap_or_default();
        let tray_tile = group.take("tray_tile_template").unwrap_or_default();
        let group_base = (group.rect.h, group.find("tray_group_grid").map_or(0, |g| g.rect.h));
        let bar = |name: &str| root.find(name).map(ProgressBar::new);
        let header_bar = bar("album_progress_bar").unwrap_or_else(|| ProgressBar::new(&Node::default()));
        let page_bar = bar("set_progress_bar").unwrap_or_else(|| ProgressBar::new(&Node::default()));
        let mut window = Window::new(root);
        window.visible = false;
        window.show("habbicon_item_popup", false);
        Self {
            window,
            templates: Templates { tile, empty, row, group, tray_tile },
            album: Album::default(),
            tab: Tab::AllSets,
            initial_tab: false,
            selected: None,
            active: None,
            hovered: None,
            popup: Popup { tile: None, ignore_until: 0.0 },
            header_bar,
            page_bar,
            row_bars: Vec::new(),
            seen: None,
            open: false,
            placed: false,
            drag: None,
            slots: Vec::new(),
            group_base,
        }
    }

    pub fn show(&mut self, ui: &mut ui::window::Frame) {
        self.open = true;
        self.window.visible = true;
        if !self.initial_tab {
            self.initial_tab = true;
            self.select_tab(Tab::AllSets);
        }
        ui.activate(self.window.id());
    }

    fn hide(&mut self) {
        self.hide_popup();
        self.open = false;
        self.window.visible = false;
    }

    fn entry(&self, tile: TileRef) -> Option<&Entry> {
        match tile {
            TileRef::Set(i) => self.selected_set()?.habbicons.get(i),
            TileRef::Tray(g, i) => self.groups().get(g)?.habbicons.get(i),
        }
    }

    fn selected_set(&self) -> Option<&SetModel> {
        self.selected.and_then(|id| self.album.set(id))
    }

    fn groups(&self) -> &[SetModel] {
        match self.tab {
            Tab::Favourites => &self.album.favourites,
            _ => &self.album.trays,
        }
    }

    fn select_tab(&mut self, tab: Tab) {
        self.tab = tab;
        self.hide_popup();
        for t in [Tab::AllSets, Tab::Owned, Tab::Favourites] {
            self.window.select(t.node(), t == tab);
        }
        self.window.show("all_sets_container", tab == Tab::AllSets);
        self.window.show("tray_container", tab != Tab::AllSets);
    }

    fn hide_popup(&mut self) {
        self.window.show("habbicon_item_popup", false);
        self.popup.tile = None;
        self.active = None;
    }

    pub fn press(&mut self, ui: &ui::window::Frame, x: i32, y: i32, now: f64) -> Option<HubAction> {
        if !self.open {
            return None;
        }
        if self.popup.tile.is_some() && now > self.popup.ignore_until {
            let inside_popup = self.window.rect_of("habbicon_item_popup").is_some_and(|r| r.contains(x, y));
            let inside_tile = self.active.and_then(|t| self.window.rect_of(&t.name())).is_some_and(|r| r.contains(x, y));
            if !inside_popup && !inside_tile {
                self.hide_popup();
            }
        }
        if !self.window.accepts(ui, x, y) {
            return None;
        }
        if self.window.drag_handle(x, y) {
            self.drag = Some((x - self.window.origin.0, y - self.window.origin.1));
        }
        let click = self.window.hit(x, y).and_then(|p| classify(&p))?;
        self.click(click, now)
    }

    fn click(&mut self, click: Click, now: f64) -> Option<HubAction> {
        match click {
            Click::Close => {
                self.hide();
                None
            }
            Click::Tab(tab) => {
                if tab != self.tab {
                    self.select_tab(tab);
                    self.seen = None;
                }
                None
            }
            Click::Row(id) => {
                self.selected = Some(id);
                self.hide_popup();
                self.seen = None;
                None
            }
            Click::Tile(tile) => {
                let entry = self.entry(tile)?.clone();
                self.active = Some(tile);
                self.popup = Popup { tile: Some(tile), ignore_until: now + POPUP_IGNORE_MS / 1000.0 };
                self.window.show("habbicon_item_popup", true);
                self.seen = None;
                (!entry.is_reward && !entry.owned && !entry.claimable).then_some(HubAction::Info(entry.habbicon_id))
            }
            Click::PopupAction => {
                let entry = self.entry(self.popup.tile?)?;
                match PopupMode::resolve(entry) {
                    PopupMode::Claim if entry.claimable => Some(HubAction::Claim(entry.habbicon_id)),
                    PopupMode::AddFavorite if entry.owned => Some(HubAction::Favorite(entry.habbicon_id)),
                    PopupMode::RemoveFavorite if entry.favorite => Some(HubAction::Unfavorite(entry.habbicon_id)),
                    _ => None,
                }
            }
            Click::PopupBuy => {
                let entry = self.entry(self.popup.tile?)?.clone();
                if entry.purchasable && entry.has_price() {
                    self.hide_popup();
                    return Some(HubAction::BuyEntry(entry));
                }
                None
            }
            Click::RewardClaim => {
                let reward = self.selected_set()?.reward.as_ref()?;
                (reward.claimable && !reward.owned && !reward.favorite).then_some(HubAction::Claim(reward.habbicon_id))
            }
            Click::RewardBuy => {
                let set = self.selected_set()?;
                let reward = set.reward.as_ref()?;
                let buyable = set.can_buy && !reward.owned && !reward.favorite && !reward.claimable;
                buyable.then(|| HubAction::BuySet(set.clone()))
            }
        }
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        if !self.open {
            return;
        }
        if let Some((dx, dy)) = self.drag {
            self.window.origin = (x - dx, y - dy);
        }
        self.window.hover(x, y, false);
        let hovered = if self.window.contains(x, y) { self.window.hit(x, y).and_then(|p| hover_of(&p)) } else { None };
        if hovered != self.hovered {
            self.hovered = hovered;
            self.apply_looks();
        }
    }

    pub fn release(&mut self) {
        self.drag = None;
    }

    pub fn wheel(&mut self, x: i32, y: i32, steps: i32) {
        if !self.open {
            return;
        }
        if self.popup.tile.is_some() {
            self.hide_popup();
        }
        if self.window.contains(x, y) {
            self.window.scroll_at(x, y, -steps * 20);
        }
    }

    pub fn update(&mut self, dt: f32) {
        if !self.open {
            return;
        }
        let ms = dt as f64 * 1000.0;
        let mut changed = false;
        if self.header_bar.update(ms) {
            changed = true;
            if let Some(n) = self.window.node_mut("album_progress_bar") {
                self.header_bar.apply(n);
            }
        }
        if self.tab == Tab::AllSets {
            if self.page_bar.update(ms) {
                changed = true;
                if let Some(n) = self.window.node_mut("set_progress_bar") {
                    self.page_bar.apply(n);
                }
            }
            for (id, bar) in &mut self.row_bars {
                if bar.update(ms) {
                    changed = true;
                    if let Some(n) = self.window.root.find_mut(&format!("{ROW_PREFIX}{id}")).and_then(|r| r.find_mut("set_row_progress_bar")) {
                        bar.apply(n);
                    }
                }
            }
        }
        if changed {
            self.window.arrange();
        }
    }

    fn apply_looks(&mut self) {
        let hovered = self.hovered;
        let active = self.active;
        let selected = self.selected;
        if let Some(list) = find_list(&mut self.window.root, "set_rail_list", ITEMLIST) {
            for row in &mut list.children {
                let Some(id) = row.name.strip_prefix(ROW_PREFIX).and_then(|id| id.parse::<i32>().ok()) else { continue };
                let (is_active, is_hovered) = (selected == Some(id), hovered == Some(Hover::Row(id)));
                let background = if is_active {
                    ROW_ACTIVE
                } else if is_hovered {
                    ROW_HOVER
                } else {
                    ROW_IDLE
                };
                let border = if is_active || is_hovered { ROW_BORDER_ACTIVE } else { ROW_BORDER_IDLE };
                if let Some(bg) = row.find_mut("set_row_background") {
                    bg.color = Some(0xFF00_0000 | background);
                }
                row.color = Some(0xFF00_0000 | border);
            }
        }
        let tiles: Vec<(TileRef, bool)> = self.tile_refs().into_iter().map(|t| (t, self.entry(t).is_some_and(|e| e.owned))).collect();
        for (tile, owned) in tiles {
            let state = if active == Some(tile) {
                2
            } else if hovered == Some(Hover::Tile(tile)) {
                1
            } else {
                0
            };
            let (base, outline) = if owned { (OWNED_BASE[state], OWNED_OUTLINE[state]) } else { (LOCKED_BASE[state], LOCKED_OUTLINE[state]) };
            let Some(node) = self.window.root.find_mut(&tile.name()) else { continue };
            if let Some(bg) = node.find_mut("tile_background") {
                bg.color = Some(0xFF00_0000 | base);
            }
            if let Some(border) = node.find_mut("tile_border") {
                border.color = Some(0xFF00_0000 | outline);
            }
        }
    }

    fn tile_refs(&self) -> Vec<TileRef> {
        match self.tab {
            Tab::AllSets => (0..self.selected_set().map_or(0, |s| s.habbicons.len())).map(TileRef::Set).collect(),
            _ => self.groups().iter().enumerate().flat_map(|(g, s)| (0..s.habbicons.len()).map(move |i| TileRef::Tray(g, i))).collect(),
        }
    }

    fn rebuild(&mut self, state: &mut State, boot: &Boot, texts: &impl Fn(&str) -> Option<String>, animate: bool) {
        let naming = Naming { library: &state.habbicons.library, texts };
        self.album = Album::build(state.habbicons.store.collections(), &naming);
        if self.selected.and_then(|id| self.album.set(id)).is_none() {
            self.selected = self.album.sets.first().map(|s| s.collection_id);
        }
        let lookup = |k: &str| texts(k);
        let stats = self.album.stats;
        let progress = texts("habbicon_book.album_progress.count")
            .unwrap_or_default()
            .fill_param("collected", &stats.collected.to_string())
            .fill_param("total", &stats.total.to_string());
        let root = &mut self.window.root;
        let set_caption = |root: &mut Node, name: &str, text: String| {
            if let Some(n) = root.find_mut(name) {
                n.caption = text;
            }
        };
        set_caption(root, "album_progress_text", progress);
        set_caption(root, "owned_habbicons_value", stats.owned.to_string());
        set_caption(root, "sets_completed_value", stats.completed_sets.to_string());
        self.header_bar.set_ratio(stats.progress(), animate);
        if let Some(n) = root.find_mut("album_progress_bar") {
            self.header_bar.apply(n);
        }
        self.build_rows(animate);
        self.build_page(boot, texts, &lookup, animate);
        if self.tab != Tab::AllSets {
            self.build_tray(texts, &lookup);
        }
        if let Some(tile) = self.popup.tile {
            match self.entry(tile).cloned() {
                Some(entry) => self.configure_popup(&entry, boot, texts),
                None => self.hide_popup(),
            }
        }
        autosize(&mut self.window, &boot.content.ui, &mut state.text);
        self.window.arrange();
        self.resize_groups();
        self.apply_looks();
        if let Some(tile) = self.popup.tile {
            self.position_popup(tile);
        }
    }

    fn build_rows(&mut self, animate: bool) {
        let mut bars = Vec::new();
        let mut rows = Vec::new();
        for set in &self.album.sets {
            let mut row = self.templates.row.clone();
            row.visible = true;
            row.name = format!("{ROW_PREFIX}{}", set.collection_id).into();
            if let Some(t) = row.find_mut("set_row_title") {
                t.caption = set.title.clone();
            }
            if let Some(t) = row.find_mut("set_row_progress_text") {
                t.caption = format!("{} / {}", set.completed, set.total);
            }
            rename_bitmap(&mut row, "set_icon", format!("{ROW_ICON_PREFIX}{}", set.collection_id));
            let mut bar = self
                .row_bars
                .iter()
                .find(|(id, _)| *id == set.collection_id)
                .map(|(_, b)| *b)
                .or_else(|| row.find("set_row_progress_bar").map(ProgressBar::new))
                .unwrap_or_else(|| ProgressBar::new(&Node::default()));
            bar.set_ratio(set.progress(), animate);
            if let Some(n) = row.find_mut("set_row_progress_bar") {
                bar.apply(n);
            }
            bars.push((set.collection_id, bar));
            rows.push(row);
        }
        self.row_bars = bars;
        if let Some(list) = find_list(&mut self.window.root, "set_rail_list", ITEMLIST) {
            list.children = rows;
        }
    }

    fn build_page(&mut self, boot: &Boot, texts: &impl Fn(&str) -> Option<String>, lookup: &impl Fn(&str) -> Option<String>, animate: bool) {
        let set = self.selected_set().cloned();
        let root = &mut self.window.root;
        let Some(page) = root.find_mut("set_page_container") else { return };
        page.visible = set.is_some();
        let caption = |page: &mut Node, name: &str, text: String| {
            if let Some(n) = page.find_mut(name) {
                n.caption = text;
            }
        };
        let Some(set) = set else {
            caption(page, "set_title", String::new());
            caption(page, "set_description", String::new());
            caption(page, "set_progress_text", String::new());
            self.page_bar.set_ratio(0.0, false);
            if let Some(n) = page.find_mut("set_progress_bar") {
                self.page_bar.apply(n);
            }
            self.refresh_reward(None, boot, lookup);
            return;
        };
        caption(page, "set_title", set.title.clone());
        caption(page, "set_description", set.description.clone());
        let progress = texts("habbicon_book.set_progress.count")
            .unwrap_or_default()
            .fill_param("collected", &set.completed.to_string())
            .fill_param("total", &set.total.to_string());
        caption(page, "set_progress_text", progress);
        self.page_bar.set_ratio(set.progress(), animate);
        if let Some(n) = page.find_mut("set_progress_bar") {
            self.page_bar.apply(n);
        }
        let mut tiles: Vec<Node> = set.habbicons.iter().enumerate().map(|(i, e)| self.tile(&self.templates.tile, TileRef::Set(i), e)).collect();
        for j in 0..VISIBLE_SLOTS.saturating_sub(tiles.len()) {
            let mut empty = self.templates.empty.clone();
            empty.visible = true;
            empty.name = format!("empty_{j}").into();
            tiles.push(empty);
        }
        if let Some(grid) = find_list(&mut self.window.root, "set_grid", ITEMGRID) {
            grid.children = tiles;
        }
        self.refresh_reward(Some(&set), boot, lookup);
    }

    fn tile(&self, template: &Node, tile: TileRef, entry: &Entry) -> Node {
        let mut node = template.clone();
        node.visible = true;
        let name = tile.name();
        rename_bitmap(&mut node, "bitmap", format!("{name}{BITMAP_SUFFIX}"));
        node.name = name.into();
        let show = |node: &mut Node, child: &str, visible: bool| {
            if let Some(n) = node.find_mut(child) {
                n.visible = visible;
            }
        };
        show(&mut node, "favorite_icon", entry.owned && entry.favorite);
        show(&mut node, "claimable_icon", entry.claimable && !entry.owned);
        show(&mut node, "locked_overlay", !entry.owned && !entry.claimable);
        node
    }

    fn refresh_reward(&mut self, set: Option<&SetModel>, boot: &Boot, lookup: &impl Fn(&str) -> Option<String>) {
        let root = &mut self.window.root;
        let reward = set.and_then(|s| s.reward.as_ref().map(|r| (s, r)));
        let Some((set, reward)) = reward else {
            for name in ["reward_panel", "reward_buy_container", "reward_action_button"] {
                if let Some(n) = root.find_mut(name) {
                    n.visible = false;
                }
            }
            if let Some(button) = root.find_mut("reward_action_button") {
                button.caption = localize("${habbicon_reward.claim}", lookup);
                disable_section(button, true);
            }
            return;
        };
        let owned = reward.owned || reward.favorite;
        let claimable = reward.claimable && !owned;
        let buyable = set.can_buy && !reward.owned && !reward.favorite && !reward.claimable;
        let description = if claimable {
            lookup("habbicon_book.reward.claimable").unwrap_or_else(|| "Reward ready to claim.".into())
        } else if owned {
            lookup("habbicon_book.reward.claimed").unwrap_or_else(|| "Reward claimed.".into())
        } else {
            lookup("habbicon_book.reward.locked").unwrap_or_else(|| "Complete this set to unlock the reward.".into())
        };
        let set_text = |root: &mut Node, name: &str, text: String| {
            if let Some(n) = root.find_mut(name) {
                n.caption = text;
            }
        };
        if let Some(n) = root.find_mut("reward_panel") {
            n.visible = true;
        }
        set_text(root, "reward_title", localize("${habbicon_book.reward.title}", lookup));
        set_text(root, "reward_description", description);
        if let Some(button) = root.find_mut("reward_action_button") {
            button.visible = true;
            button.caption = localize(if owned { "${habbicon_reward.claimed}" } else { "${habbicon_reward.claim}" }, lookup);
            disable_section(button, !claimable);
        }
        if let Some(n) = root.find_mut("reward_buy_container") {
            n.visible = buyable;
        }
        if buyable {
            let icons = CurrencyIcons::new(boot.gamedata.clone());
            if let Some(n) = root.find_mut("reward_buy_credits_row") {
                n.visible = set.price_credits > 0 || set.price_activity_points <= 0;
            }
            set_text(root, "reward_buy_price", set.price_credits.max(0).to_string());
            if let Some(n) = root.find_mut("reward_buy_activity_points_row") {
                n.visible = set.price_activity_points > 0;
            }
            set_text(root, "reward_buy_activity_points", set.price_activity_points.max(0).to_string());
            if let Some(icon) = root.find_mut("reward_buy_activity_points_icon") {
                icon.style = icons.style(set.activity_point_type, false);
            }
        }
    }

    fn build_tray(&mut self, texts: &impl Fn(&str) -> Option<String>, lookup: &impl Fn(&str) -> Option<String>) {
        let favourites = self.tab == Tab::Favourites;
        let groups = self.groups().to_vec();
        let summary = if groups.is_empty() {
            localize(if favourites { "${habbicon_book.tray.empty.favourited}" } else { "${habbicon_book.tray.empty.owned}" }, lookup)
        } else {
            let key = if favourites { "habbicon_book.tray.favourited.summary" } else { "habbicon_book.tray.owned.summary" };
            let count: usize = groups.iter().map(|g| g.habbicons.len()).sum();
            texts(key).unwrap_or_default().fill_param("count", &count.to_string())
        };
        let title = localize(if favourites { "${habbicon_book.tab.favourited}" } else { "${habbicon_book.tab.owned}" }, lookup);
        let nodes: Vec<Node> = groups
            .iter()
            .enumerate()
            .map(|(g, group)| {
                let mut node = self.templates.group.clone();
                node.visible = true;
                node.name = format!("group_{g}").into();
                if let Some(t) = node.find_mut("tray_group_title") {
                    t.caption = localize(&group.title, lookup);
                }
                if let Some(grid) = node.find_mut("tray_group_grid") {
                    grid.children =
                        group.habbicons.iter().enumerate().map(|(i, e)| self.tile(&self.templates.tray_tile, TileRef::Tray(g, i), e)).collect();
                }
                node
            })
            .collect();
        let root = &mut self.window.root;
        if let Some(n) = root.find_mut("tray_title") {
            n.caption = title;
        }
        if let Some(n) = root.find_mut("tray_summary") {
            n.caption = summary;
        }
        if let Some(list) = find_list(root, "tray_group_list", ITEMLIST) {
            list.children = nodes;
            list.scroll = 0;
        }
    }

    fn resize_groups(&mut self) {
        let (base_h, base_grid) = self.group_base;
        let Some(list) = find_list(&mut self.window.root, "tray_group_list", ITEMLIST) else { return };
        let mut changed = false;
        for group in &mut list.children {
            let Some(grid) = group.find_mut("tray_group_grid") else { continue };
            grid.rect.h = grid.rect.h.max(base_grid);
            let bottom = grid.rect.y + grid.rect.h + TRAY_BOTTOM_PADDING;
            let height = base_h.max(bottom);
            if group.rect.h != height {
                group.rect.h = height;
                changed = true;
            }
        }
        if changed {
            self.window.arrange();
        }
    }

    fn configure_popup(&mut self, entry: &Entry, boot: &Boot, texts: &impl Fn(&str) -> Option<String>) {
        let mode = PopupMode::resolve(entry);
        let localized = |key: &str, fallback: &str| texts(key).filter(|t| !t.is_empty()).unwrap_or_else(|| fallback.to_string());
        let described = matches!(mode, PopupMode::Purchase | PopupMode::Info);
        let purchase = mode == PopupMode::Purchase;
        let action = !purchase && mode != PopupMode::Info;
        let description = if purchase {
            localized("habbicon.popup.desc.not_owned", "Not owned")
        } else if mode == PopupMode::Info && entry.is_reward {
            if entry.owned || entry.favorite {
                localized("generic.owned", "Owned")
            } else if entry.claimable {
                localized("habbicon_reward.claim", "Claim")
            } else {
                localized("habbicon.popup.desc.locked", "Locked")
            }
        } else if entry.owned || entry.favorite {
            localized("generic.owned", "Owned")
        } else {
            localized("habbicon.popup.desc.not_owned", "Not owned")
        };
        let root = &mut self.window.root;
        if let Some(n) = root.find_mut("habbicon_popup_title") {
            n.caption = if entry.name.is_empty() { "Habbicon".into() } else { entry.name.clone() };
        }
        if let Some(n) = root.find_mut("habbicon_popup_description") {
            n.visible = described;
            if described {
                n.caption = description;
            }
        }
        if let Some(n) = root.find_mut("habbicon_popup_bottom_bar") {
            n.visible = purchase;
        }
        if let Some(n) = root.find_mut("habbicon_popup_action_row") {
            n.visible = action;
        }
        let button = match mode {
            PopupMode::Claim => Some((localized("habbicon_reward.claim", "Claim"), CLAIM_COLOR)),
            PopupMode::RemoveFavorite => Some((localized("habbicon.favourite.remove", "Remove from favourites"), UNFAVORITE_COLOR)),
            PopupMode::AddFavorite => Some((localized("habbicon.favourite.add", "Add to favourites"), CLAIM_COLOR)),
            _ => None,
        };
        if let Some(n) = root.find_mut("habbicon_popup_action_button")
            && let Some((caption, color)) = button
        {
            n.color = Some(color);
            if action {
                n.caption = caption;
            }
        }
        if purchase {
            let icons = CurrencyIcons::new(boot.gamedata.clone());
            let credits = entry.price_credits > 0 || entry.price_activity_points <= 0;
            if let Some(n) = root.find_mut("habbicon_popup_credits_row") {
                n.visible = credits;
            }
            if let Some(n) = root.find_mut("habbicon_popup_price") {
                n.caption = entry.price_credits.max(0).to_string();
            }
            if let Some(n) = root.find_mut("habbicon_popup_activity_points_row") {
                n.visible = entry.price_activity_points > 0;
            }
            if let Some(n) = root.find_mut("habbicon_popup_activity_points") {
                n.caption = entry.price_activity_points.max(0).to_string();
            }
            if let Some(n) = root.find_mut("habbicon_popup_activity_points_icon") {
                n.style = icons.style(entry.activity_point_type, false);
            }
        }
    }

    fn align_popup_prices(&mut self) {
        let root = &self.window.root;
        let width = |row: &str, text: &str| -> i32 {
            root.find(row).filter(|r| r.visible).and_then(|r| r.find(text)).map_or(0, |t| t.rect.w)
        };
        let d = width("habbicon_popup_credits_row", "habbicon_popup_price").max(width("habbicon_popup_activity_points_row", "habbicon_popup_activity_points"));
        for (row, icon) in [("habbicon_popup_credits_row", "habbicon_popup_currency_icon"), ("habbicon_popup_activity_points_row", "habbicon_popup_activity_points_icon")] {
            if let Some(holder) = self.window.root.find_mut(row).and_then(|r| r.children.iter_mut().find(|c| c.find(icon).is_some())) {
                holder.rect.x = d + 4;
            }
        }
    }

    fn position_popup(&mut self, tile: TileRef) {
        self.align_popup_prices();
        self.window.arrange();
        let (Some(t), Some(layer), Some(popup)) =
            (self.window.rect_of(&tile.name()), self.window.rect_of("habbicon_popup_layer"), self.window.rect_of("habbicon_item_popup"))
        else {
            return;
        };
        let max_x = POPUP_MARGIN.max(layer.w - popup.w - POPUP_MARGIN);
        let x = (t.x - layer.x + ((t.w - popup.w) as f64 * 0.5) as i32).clamp(POPUP_MARGIN, max_x);
        let max_y = (layer.h - popup.h).max(0);
        let y = (t.y - layer.y - popup.h + POPUP_OFFSET).clamp(0, max_y);
        if let Some(n) = self.window.root.find_mut("habbicon_item_popup") {
            n.rect.x = x;
            n.rect.y = y;
        }
    }

    fn fill_slots(&mut self, state: &mut State) {
        self.slots.iter_mut().for_each(|(_, q)| q.clear());
        let mut used = 0;
        let white = state.screen.white;
        let mut push = |slots: &mut Vec<(String, Vec<Quad>)>, name: String, quad: Option<Quad>| {
            if used >= slots.len() {
                slots.push((String::new(), Vec::new()));
            }
            let slot = &mut slots[used];
            slot.0 = name;
            slot.1.extend(quad);
            used += 1;
        };
        let habbicons = &mut state.habbicons;
        let assets = &mut state.assets;
        let tiles = self.tile_refs();
        for tile in tiles {
            let Some(entry) = self.entry(tile) else { continue };
            let lit = entry.owned || entry.claimable;
            let name = format!("{}{BITMAP_SUFFIX}", tile.name());
            let variant = if lit { Variant::Full } else { Variant::Dimmed };
            let key = ImageKey::Habbicon { id: entry.habbicon_id, source: Source::Preview, variant };
            let quad = habbicons.library.image(assets, key).and_then(|tex| self.window.root.find(&name).map(|n| placed_quad(tex, n)));
            push(&mut self.slots, name, quad);
        }
        if self.tab == Tab::AllSets {
            for set in &self.album.sets {
                let name = format!("{ROW_ICON_PREFIX}{}", set.collection_id);
                let quad = set
                    .habbicons
                    .first()
                    .and_then(|first| habbicons.library.image(assets, ImageKey::preview(first.habbicon_id)))
                    .and_then(|tex| self.window.root.find(&name).map(|n| placed_quad(tex, n)));
                push(&mut self.slots, name, quad);
            }
            if let Some(reward) = self.selected_set().and_then(|s| s.reward.as_ref()) {
                let quad = match habbicons.library.image(assets, ImageKey::preview(reward.habbicon_id)) {
                    Some(tex) => self.window.root.find("reward_habbicon").map(|n| placed_quad(tex, n)),
                    None => Some(solid_quad(white, 40, 40, FALLBACK_COLOR)),
                };
                push(&mut self.slots, "reward_habbicon".into(), quad);
            }
        }
        self.slots.truncate(used.max(1));
    }

    pub fn draw(&mut self, boot: &Boot, state: &mut State, texts: &impl Fn(&str) -> Option<String>, frame: &mut Frame) {
        if !self.open {
            return;
        }
        let seen = (state.habbicons.store.revisions(), state.habbicons.library.revision());
        if self.seen != Some(seen) {
            let animate = self.seen.is_some();
            self.seen = Some(seen);
            self.rebuild(state, boot, texts, animate);
        }
        if !self.placed {
            let b = self.window.root.rect;
            self.window.origin = ((state.screen.width as i32 - b.w) / 2 - b.x, (state.screen.height as i32 - b.h) / 2 - b.y);
            self.placed = true;
        }
        self.fill_slots(state);
        let slots: Vec<(&str, &[Quad])> = self.slots.iter().map(|(n, q)| (n.as_str(), q.as_slice())).collect();
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&slots)
            .window(&mut self.window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_map_tiles_rows_and_tabs() {
        let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["HabbiconHub", "set_grid", "tile_3", "tile_3_bitmap"])), Some(Click::Tile(TileRef::Set(3))));
        assert_eq!(classify(&path(&["x", "group_1", "tray_1_4"])), Some(Click::Tile(TileRef::Tray(1, 4))));
        assert_eq!(classify(&path(&["x", "set_rail_list", "set_row_12", "set_row_title"])), Some(Click::Row(12)));
        assert_eq!(classify(&path(&["x", "tab_context", "tab_owned"])), Some(Click::Tab(Tab::Owned)));
        assert_eq!(classify(&path(&["x", "habbicon_popup_bottom_bar", "habbicon_popup_buy_button"])), Some(Click::PopupBuy));
        assert_eq!(classify(&path(&["x", "set_icon_3"])), None);
    }
}
