mod looks;
mod page;
mod popup;
mod targets;

use render::Quad;
use ui::layout::{Layout, Node};
use ui::window::Window;

use self::popup::Popup;
use self::targets::{Click, Hover, Tab, TileRef, classify, hover_of};
use super::model::{Album, Entry, Naming, PopupMode, SetModel};
use super::progress::ProgressBar;
use crate::content::localization::Params;
use crate::habbicons::store::Revisions;
use crate::host::{Boot, Frame, State};
use crate::windows::{WindowPainter, autosize};

const ITEMLIST: &str = "_ITEMLIST";
const POPUP_IGNORE_MS: f64 = 75.0;
const ROW_PREFIX: &str = "set_row_";
const BITMAP_SUFFIX: &str = "_bitmap";

#[derive(Debug, Clone)]
pub enum HubAction {
    Info(i32),
    Claim(i32),
    Favorite(i32),
    Unfavorite(i32),
    BuyEntry(Entry),
    BuySet(SetModel),
}

struct Templates {
    tile: Node,
    empty: Node,
    row: Node,
    group: Node,
    tray_tile: Node,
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
                    if let Some(n) =
                        self.window.root.find_mut(&format!("{ROW_PREFIX}{id}")).and_then(|r| r.find_mut("set_row_progress_bar"))
                    {
                        bar.apply(n);
                    }
                }
            }
        }
        if changed {
            self.window.arrange();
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
            self.window.center(state.screen.size());
            self.placed = true;
        }
        self.fill_slots(state);
        let slots: Vec<(&str, &[Quad])> = self.slots.iter().map(|(n, q)| (n.as_str(), q.as_slice())).collect();
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&slots)
            .window(&mut self.window, &mut state.ui);
    }
}
