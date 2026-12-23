use proto::messages::{BuildersClubQueryFurniCount, CatalogIndex, CatalogPage};

use super::awaited::Awaited;
use super::bundle::Quantity;
use super::pictures::Drawings;
use super::recolor::Recolor;
use super::search::SearchBox;
use super::shelf::Shelf;
use super::song_preview::SongPreview;
use super::tree::{Navigation, Row};
use super::trophy::TrophyPicker;
use super::view::{CatalogView, Preview};
use super::warehouse::Sought;
use super::widgets::PageWidgets;
use super::{Catalog, DEEP_HIERARCHY};
use crate::host::{Ctx, Placement};

const NORMAL: &str = "NORMAL";
const BUILDER: &str = "BUILDERS_CLUB";
const LINK_ID: &str = "catalog";
const LINK_OPEN: &str = "open";
const LINK_WAREHOUSE: &str = "warehouse";
const LINK_CLUB: &str = "club_buy";
const SURPRISE: f64 = 0.6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CatalogType {
    #[default]
    Normal,
    Builder,
}

impl CatalogType {
    pub fn wire(self) -> &'static str {
        match self {
            Self::Normal => NORMAL,
            Self::Builder => BUILDER,
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            NORMAL => Some(Self::Normal),
            BUILDER => Some(Self::Builder),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Requested {
    Name(String),
    Offer(i32),
    Furni(Sought),
    Page { page_id: i32, offer_id: i32 },
}

#[derive(Default)]
pub(super) struct Pane {
    view: Option<CatalogView>,
    navigation: Option<Navigation>,
    rows: Vec<Row>,
    hovered: Option<usize>,
    page: Option<CatalogPage>,
    loading: Option<i32>,
    index_awaited: Awaited,
    page_awaited: Awaited<i32>,
    requested_page: Option<Requested>,
    search: SearchBox,
    voucher: String,
    selected: Option<usize>,
    extra: String,
    direction: i32,
    rotatable: Option<bool>,
    dirty: bool,
    quantity: Quantity,
    quantity_text: String,
    bundle: bool,
    trophies: Option<TrophyPicker>,
    recolor: Option<Recolor>,
    songs: Option<SongPreview>,
    shelf: Shelf,
    drawings: Drawings,
    preview: Option<Preview>,
    widgets: PageWidgets,
    visible: bool,
}

impl Pane {
    pub(super) fn navigation(&self) -> &Option<Navigation> {
        &self.navigation
    }

    pub(super) fn is_kept_waiting(&self) -> bool {
        self.visible && (self.navigation.is_none() || self.loading.is_some())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Link {
    Open(Option<String>),
    Warehouse(Option<String>),
    BuyClub,
}

pub fn parse_link(link: &str) -> Option<Link> {
    let mut parts = link.split('/');
    if parts.next() != Some(LINK_ID) {
        return None;
    }
    let (kind, page) = (parts.next()?, parts.next().map(str::to_string));
    match kind {
        LINK_OPEN => Some(Link::Open(page)),
        LINK_WAREHOUSE => Some(Link::Warehouse(page)),
        LINK_CLUB => Some(Link::BuyClub),
        _ => None,
    }
}

impl Catalog {
    fn swap_pane(&mut self) {
        let p = &mut *self.parked;
        std::mem::swap(&mut self.view, &mut p.view);
        std::mem::swap(&mut self.navigation, &mut p.navigation);
        std::mem::swap(&mut self.rows, &mut p.rows);
        std::mem::swap(&mut self.hovered, &mut p.hovered);
        std::mem::swap(&mut self.page, &mut p.page);
        std::mem::swap(&mut self.loading, &mut p.loading);
        std::mem::swap(&mut self.index_awaited, &mut p.index_awaited);
        std::mem::swap(&mut self.page_awaited, &mut p.page_awaited);
        std::mem::swap(&mut self.requested_page, &mut p.requested_page);
        std::mem::swap(&mut self.search, &mut p.search);
        std::mem::swap(&mut self.voucher, &mut p.voucher);
        std::mem::swap(&mut self.selected, &mut p.selected);
        std::mem::swap(&mut self.extra, &mut p.extra);
        std::mem::swap(&mut self.direction, &mut p.direction);
        std::mem::swap(&mut self.rotatable, &mut p.rotatable);
        std::mem::swap(&mut self.dirty, &mut p.dirty);
        std::mem::swap(&mut self.quantity, &mut p.quantity);
        std::mem::swap(&mut self.quantity_text, &mut p.quantity_text);
        std::mem::swap(&mut self.bundle, &mut p.bundle);
        std::mem::swap(&mut self.trophies, &mut p.trophies);
        std::mem::swap(&mut self.recolor, &mut p.recolor);
        std::mem::swap(&mut self.songs, &mut p.songs);
        std::mem::swap(&mut self.shelf, &mut p.shelf);
        std::mem::swap(&mut self.drawings, &mut p.drawings);
        std::mem::swap(&mut self.preview, &mut p.preview);
        std::mem::swap(&mut self.widgets, &mut p.widgets);
        std::mem::swap(&mut self.visible, &mut p.visible);
    }

    pub(super) fn other(&self) -> CatalogType {
        match self.mode {
            CatalogType::Normal => CatalogType::Builder,
            CatalogType::Builder => CatalogType::Normal,
        }
    }

    pub(super) fn other_visible(&self) -> bool {
        self.parked.visible
    }

    pub(super) fn other_window_at(&self, ui: &ui::window::Frame, x: i32, y: i32) -> bool {
        self.parked.visible && self.parked.view.as_ref().is_some_and(|v| v.window.accepts(ui, x, y))
    }

    pub(super) fn activate(&mut self, mode: CatalogType) {
        if mode == self.mode {
            return;
        }
        self.swap_pane();
        self.mode = mode;
    }

    pub(super) fn in_mode(&mut self, ctx: &mut Ctx, mode: CatalogType, f: impl FnOnce(&mut Self, &mut Ctx)) {
        let active = self.mode;
        if mode == active {
            f(self, ctx);
            return;
        }
        self.swap_pane();
        self.mode = mode;
        f(self, ctx);
        self.swap_pane();
        self.mode = active;
    }

    pub(super) fn toggle_catalog(&mut self, ctx: &mut Ctx, mode: CatalogType, force: bool, front: bool) {
        let mode = if crate::session::builders_club::enabled(ctx.state) { mode } else { CatalogType::Normal };
        self.cancel_builder_insert(ctx);
        self.activate(mode);
        let shown = self.visible;
        if mode == CatalogType::Builder {
            ctx.post(&BuildersClubQueryFurniCount);
        }
        if self.navigation.is_none() && !(shown && self.index_awaited.is_asked()) {
            self.request_index(ctx);
        }
        if shown && !force {
            self.visible = false;
            return;
        }
        self.additions.catalog_shown(ctx);
        self.visible = true;
        if let Some(view) = self.view.as_ref() {
            ctx.state.ui.activate(view.window.id());
        }
        if front && self.page.is_none() && self.navigation.is_some() {
            self.open_front_page(ctx);
        }
        self.builder_seen = None;
    }

    pub(super) fn open_catalog_page(&mut self, ctx: &mut Ctx, name: &str, mode: CatalogType) {
        self.toggle_catalog(ctx, mode, true, false);
        if self.navigation.is_some() {
            self.open_page(ctx, name);
        } else {
            self.requested_page = Some(Requested::Name(name.to_string()));
        }
    }

    fn initialized(&self, mode: CatalogType) -> bool {
        if mode == self.mode { self.navigation.is_some() } else { self.parked.navigation.is_some() }
    }

    pub(super) fn open_offer(&mut self, ctx: &mut Ctx, offer_id: i32, mode: CatalogType) {
        if self.initialized(mode) {
            self.toggle_catalog(ctx, mode, true, false);
            if !self.open_offer_page(ctx, offer_id, false) && self.page.is_none() {
                self.open_front_page(ctx);
            }
            return;
        }
        self.toggle_catalog(ctx, mode, true, true);
        self.requested_page = Some(Requested::Offer(offer_id));
    }

    pub(super) fn open_catalog_page_by_id(&mut self, ctx: &mut Ctx, page_id: i32, offer_id: i32) {
        if self.initialized(CatalogType::Normal) {
            self.toggle_catalog(ctx, CatalogType::Normal, true, false);
            self.open_page_by_id(ctx, page_id, offer_id);
            return;
        }
        self.toggle_catalog(ctx, CatalogType::Normal, false, true);
        self.requested_page = Some(Requested::Page { page_id, offer_id });
    }

    fn open_page_by_id(&mut self, ctx: &mut Ctx, page_id: i32, offer_id: i32) {
        let Some(nav) = self.navigation.as_mut() else { return };
        let Some(path) = nav.find(|n| n.page_id == page_id) else { return };
        nav.open_at(&path);
        self.load_page(ctx, page_id, offer_id);
        self.refresh_tree(ctx);
    }

    pub(super) fn open_offer_page(&mut self, ctx: &mut Ctx, offer_id: i32, visible_only: bool) -> bool {
        let Some(nav) = self.navigation.as_mut() else { return false };
        let Some(path) = nav.find(|n| n.offer_ids.contains(&offer_id) && (n.visible || !visible_only)) else { return false };
        let Some(page_id) = nav.node(&path).map(|n| n.page_id) else { return false };
        nav.open_at(&path);
        self.load_page(ctx, page_id, offer_id);
        self.refresh_tree(ctx);
        true
    }

    pub(super) fn link(&mut self, ctx: &mut Ctx, link: &str) {
        match parse_link(link) {
            Some(Link::Open(Some(page))) => self.open_catalog_page(ctx, &page, CatalogType::Normal),
            Some(Link::Open(None)) => self.toggle_catalog(ctx, CatalogType::Normal, true, true),
            Some(Link::Warehouse(Some(page))) => self.open_catalog_page(ctx, &page, CatalogType::Builder),
            Some(Link::Warehouse(None)) => self.toggle_catalog(ctx, CatalogType::Builder, true, true),
            Some(Link::BuyClub) => ctx.emit(crate::session::club::open_center()),
            None => {}
        }
    }

    pub(super) fn cancel_builder_insert(&mut self, ctx: &mut Ctx) {
        if matches!(ctx.state.placing, Some(Placement::Builder { .. }))
            && ctx.state.builders_club.insert.as_ref().is_some_and(|i| i.source == crate::session::builders_club::InsertSource::Catalog)
        {
            ctx.state.placing = None;
            ctx.state.builders_club.insert = None;
        }
        self.placement.forget();
        self.cancel_carried_purchase(ctx);
    }

    pub(super) fn receive_index(&mut self, ctx: &mut Ctx, index: CatalogIndex) {
        let deep = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(DEEP_HIERARCHY)).is_none_or(|v| v != "false");
        self.additions.report(index.new_additions);
        let mut root = index.root;
        if self.mode == CatalogType::Normal
            && let Some(boot) = ctx.state.boot.as_ref()
        {
            super::market::insert_private_pages(&mut root, |k| boot.gamedata.texts.get(k));
        }
        self.index_awaited.answered();
        self.navigation = Some(Navigation::new(root, deep));
        self.page = None;
        self.loading = None;
        self.rebuild_tabs(ctx);
        match self.requested_page.take() {
            Some(Requested::Name(name)) => self.open_page(ctx, &name),
            Some(Requested::Page { page_id, offer_id }) => self.open_page_by_id(ctx, page_id, offer_id),
            Some(Requested::Offer(offer_id)) => {
                if !self.open_offer_page(ctx, offer_id, true) {
                    self.open_front_page(ctx);
                }
            }
            Some(Requested::Furni(sought)) => self.show_warehouse_furni(ctx, sought),
            None if ctx.state.boot.as_ref().is_some_and(|b| self.additions.offer_page(&b.gamedata.variables, self.mode)) => {}
            None => self.open_front_page(ctx),
        }
    }

    pub(super) fn open_front_page(&mut self, ctx: &mut Ctx) {
        let page = self.tab_index(0).and_then(|tab| self.navigation.as_mut()?.select_tab(tab));
        self.navigate(ctx, page);
    }

    pub(super) fn receive_page(&mut self, ctx: &mut Ctx, mut page: CatalogPage) {
        if let Some(boot) = ctx.state.boot.as_ref() {
            for offer in &mut page.offers {
                super::product::count_storage_sets(offer, &boot.gamedata.furnidata);
            }
        }
        page.offers.retain(|offer| super::product::is_listed(offer, self.mode));
        if !page.front_page.is_empty() {
            self.front_items = page.front_page.clone();
        }
        if self.loading.is_some_and(|requested| requested != page.page_id) {
            return;
        }
        self.loading = None;
        self.page = Some(page);
        self.show_page(ctx);
        if self.mode == CatalogType::Builder {
            self.select_sought(ctx);
        }
        self.confirm_asked(ctx);
    }

    /// Asks whether to buy what somebody else than the player chose.
    fn confirm_asked(&mut self, ctx: &mut Ctx) {
        let (Some(asked), Some(page)) = (self.asked_purchase.take(), self.page.as_ref()) else { return };
        if let Some(index) = page.offers.iter().position(|offer| offer.id == asked) {
            self.select(ctx, Some(index));
            self.confirm(ctx, false);
            if let Some(confirmation) = self.confirmation.as_mut() {
                confirmation.ready_at = ctx.time() + SURPRISE;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_links_open_the_shop_or_the_warehouse() {
        assert_eq!(parse_link("catalog/open/norja"), Some(Link::Open(Some("norja".into()))));
        assert_eq!(parse_link("catalog/open"), Some(Link::Open(None)));
        assert_eq!(parse_link("catalog/warehouse"), Some(Link::Warehouse(None)));
        assert_eq!(parse_link("catalog/warehouse/bc_try"), Some(Link::Warehouse(Some("bc_try".into()))));
        assert_eq!(parse_link("catalog/club_buy"), Some(Link::BuyClub));
        assert_eq!(parse_link("inventory/open"), None);
        assert_eq!(CatalogType::parse(CatalogType::Builder.wire()), Some(CatalogType::Builder));
    }
}
