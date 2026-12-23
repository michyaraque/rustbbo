mod model;
pub mod thumb;

use proto::messages::{GetNftTradeInventory, parse_nft_assets};
use proto::wire::Reader;
use render::Quad;
use ui::layout::Node;
use ui::skin::State;
use ui::window::Caret;

use self::model::{KINDS, TokenFilter, TokenStock};
use self::thumb::{TokenFace, TokenThumb};
use super::pages::{PageClick, Pages};
use super::view::{Category, InventoryView, Menu, Phase, TOKEN_PREFIX};
use super::{Inventory, NAME, variable};
use crate::collectibles::names;
use crate::collectibles::preview::ProductPreview;
use crate::host::{Ctx, Focus};
use crate::imaging::product_icon::{Catalogue, ProductIcons};
use crate::windows::lazy_grid::LazyGrid;

pub const PACKET: &str = "TradeNftAssetInventory";
pub const FILTER_FIELD: &str = "token_filter";
pub const COUNT_FIELD: &str = "token_count";
pub const OFFER_BUTTON: &str = "offertotrade_btn";
pub const COUNT_INPUT: &str = "offertotrade_cnt";
const TRADING_ENABLED: &str = "web3trade.enabled";
const GRID: &str = "item_grid";
const PARTS: [&str; 3] = ["grid_container", "options_container", "preview_container"];
const PREVIEW: &str = "nft_image";
const PREVIEW_SLOT: &str = "token_preview";
const EVERYTHING: &str = "inventory.filter.option.everything";
const EVERYTHING_DEFAULT: &str = "Everything";
const TYPE_LABEL: &str = "collectibles.item.type";

pub struct Tokens {
    stock: TokenStock,
    thumb: Option<TokenThumb>,
    grid: LazyGrid,
    icons: ProductIcons,
    preview: ProductPreview,
    typed: String,
    count: String,
}

impl Default for Tokens {
    fn default() -> Self {
        Self {
            stock: TokenStock::default(),
            thumb: None,
            grid: LazyGrid::default(),
            icons: ProductIcons::default(),
            preview: ProductPreview::new(PREVIEW_SLOT),
            typed: String::new(),
            count: "1".into(),
        }
    }
}

impl Tokens {
    pub fn phase(&self) -> Phase {
        match (self.stock.loaded, self.stock.is_empty()) {
            (false, _) => Phase::Loading,
            (true, true) => Phase::Empty,
            (true, false) => Phase::Content,
        }
    }

    pub fn lock(&mut self, assets: impl Iterator<Item = i64>) {
        self.stock.lock(assets);
    }

    pub fn trade_started(&mut self) {
        self.stock.trade_started();
    }

    pub fn trade_completed(&mut self) {
        self.stock.trade_completed();
    }

    pub fn pages(&self) -> Pages {
        self.stock.pages
    }

    pub fn typed(&self) -> &str {
        &self.typed
    }

    pub fn count(&self) -> &str {
        &self.count
    }

    pub fn bitmaps(&self) -> Vec<(&str, &[Quad])> {
        self.icons.bitmaps().chain([(self.preview.slot(), self.preview.quads())]).collect()
    }

    fn refresh_grid(&mut self, ctx: &Ctx, grid: &mut Node) {
        let (Some(boot), Some(thumb)) = (ctx.state.boot.as_ref(), self.thumb.as_ref()) else { return };
        let catalogue = Catalogue { ui: &boot.content.ui, chat: &boot.content.chat, gamedata: &boot.gamedata };
        let Self { stock, grid: cells, icons, .. } = self;
        let mut started = false;
        cells.refresh(grid, thumb.size(), |cell| {
            if !std::mem::replace(&mut started, true) {
                icons.clear();
            }
            let index = stock.page()[cell];
            let group = &stock.groups()[index];
            let face = TokenFace { free: group.free(), selected: stock.is_selected(group), unseen: false };
            thumb.node(format!("{TOKEN_PREFIX}{index}"), &format!("{TOKEN_PREFIX}{index}:icon"), &group.item, face, icons, &catalogue)
        });
    }
}

pub fn trading_enabled(ctx: &Ctx) -> bool {
    variable(ctx, TRADING_ENABLED).is_some_and(|value| matches!(value.to_lowercase().as_str(), "1" | "true"))
}

impl InventoryView {
    fn show_token(&mut self, name: String, kind: String, offerable: bool) {
        self.window.caption("nft_name", name);
        self.window.caption("nft_type", kind);
        if let Some(button) = self.tab_node_mut(Category::Collectibles, OFFER_BUTTON) {
            button.state = if offerable { State::Default } else { State::Disabled };
        }
    }

    pub fn set_token_count(&mut self, text: &str, focused: bool) {
        self.write(Category::Collectibles, COUNT_INPUT, text, Caret::when(focused));
    }
}

impl Inventory {
    pub(super) fn tokens_packet(&mut self, ctx: &mut Ctx, r: &mut Reader) {
        let Ok(assets) = parse_nft_assets(r) else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        self.tokens.stock.receive(assets, |item| names::item_name(&boot.gamedata, item));
        self.refresh_tokens(ctx);
    }

    pub(super) fn request_tokens(&mut self, ctx: &mut Ctx) {
        if self.tokens.stock.request() {
            ctx.post(&GetNftTradeInventory);
        }
    }

    pub(super) fn request_tokens_again(&self, ctx: &mut Ctx) {
        if self.tokens.stock.was_requested() {
            ctx.post(&GetNftTradeInventory);
        }
    }

    pub(super) fn prepare_tokens(&mut self, ctx: &mut Ctx) {
        if self.tokens.thumb.is_some() {
            return;
        }
        self.tokens.thumb = ctx.state.instantiate("inventory_thumb_nft").map(TokenThumb::new);
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(view) = self.view.as_mut() else { return };
        if let Some(widget) = view.tab_node_mut(Category::Collectibles, PREVIEW) {
            ProductPreview::build(ctx.state, widget, PREVIEW_SLOT);
        }
        let texts = &boot.gamedata.texts;
        let everything = texts.get(EVERYTHING).unwrap_or_else(|| EVERYTHING_DEFAULT.into());
        let kinds = KINDS.iter().map(|kind| names::product_type(&boot.gamedata, *kind));
        view.populate(Menu::TokenKind, std::iter::once(everything).chain(kinds).collect(), 0);
    }

    pub(super) fn refresh_tokens(&mut self, ctx: &mut Ctx) {
        self.prepare_tokens(ctx);
        self.tokens.stock.select_first();
        self.tokens.grid.set_cells(self.tokens.stock.page().len());
        let phase = self.phase();
        let current = self.current() == Category::Collectibles;
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Self { tokens, view: Some(view), hovered_page, .. } = self else { return };
        view.set_pages(Category::Collectibles, tokens.stock.pages, *hovered_page);
        view.set_content(Category::Collectibles, &PARTS, tokens.phase() == Phase::Content);
        if let Some(group) = tokens.stock.selected_group() {
            let label = boot.gamedata.texts.get(TYPE_LABEL).unwrap_or_else(|| TYPE_LABEL.into());
            let kind = format!("{label}: {}", names::product_type(&boot.gamedata, group.item.product_type));
            view.show_token(group.name.clone(), kind, group.free() > 0);
            if let Some(widget) = view.tab_node_mut(Category::Collectibles, PREVIEW) {
                tokens.preview.show(widget, ctx.state, &group.item);
            }
        }
        if current {
            view.set_phase(phase);
        }
        view.window.arrange();
    }

    pub(super) fn draw_tokens(&mut self, ctx: &mut Ctx) {
        let Some(view) = self.view.as_mut() else { return };
        if let Some(grid) = view.tab_node_mut(Category::Collectibles, GRID).and_then(|grid| grid.find_tag_mut("_ITEMGRID")) {
            self.tokens.refresh_grid(ctx, grid);
        }
        view.window.arrange();
        self.tokens.icons.draw(ctx.state);
        let time_ms = ctx.time() * 1000.0;
        self.tokens.preview.draw(ctx.state, time_ms);
    }

    pub(super) fn filter_tokens(&mut self, ctx: &mut Ctx) {
        let selection = self.view.as_ref().and_then(|view| view.menu(Menu::TokenKind)).and_then(ui::dropmenu::selection).unwrap_or(0);
        let kind = selection.checked_sub(1).and_then(|index| KINDS.get(index)).copied();
        self.tokens.stock.set_filter(TokenFilter { text: self.tokens.typed.clone(), kind });
        self.refresh_tokens(ctx);
    }

    pub(super) fn type_token_filter(&mut self, text: &str) {
        if self.tokens.typed != text {
            self.tokens.typed = text.to_string();
        }
    }

    pub(super) fn type_token_count(&mut self, text: &str) {
        if self.tokens.count != text {
            self.tokens.count = text.to_string();
        }
    }

    pub(super) fn focus_token_count(&self, ctx: &mut Ctx) {
        ctx.state.focus = Some(Focus::new(NAME, COUNT_FIELD, self.tokens.count.clone()));
    }

    pub(super) fn select_token(&mut self, ctx: &mut Ctx, index: usize) {
        if self.tokens.stock.select(index) {
            self.refresh_tokens(ctx);
        }
    }

    pub(super) fn show_token_page(&mut self, ctx: &mut Ctx, page: PageClick) {
        if self.tokens.stock.pages.turn(page) {
            if let Some(view) = self.view.as_mut() {
                view.scroll_to_top(Category::Collectibles, GRID);
            }
            self.refresh_tokens(ctx);
        }
    }

    pub(super) fn offer_tokens(&mut self, ctx: &mut Ctx) {
        let Some(free) = self.tokens.stock.selected_group().map(|group| group.free()).filter(|free| *free > 0) else { return };
        let count = self.tokens.count.trim().parse::<usize>().unwrap_or(1).max(1).min(free);
        self.tokens.count = count.to_string();
        if let Some(focus) = ctx.state.focus.as_mut().filter(|focus| focus.is(NAME, COUNT_FIELD)) {
            *focus = Focus::new(NAME, COUNT_FIELD, self.tokens.count.clone());
        }
        self.trade_tokens(ctx, count);
    }

    pub(super) fn offer_token(&mut self, ctx: &mut Ctx) {
        self.trade_tokens(ctx, 1);
    }

    fn trade_tokens(&mut self, ctx: &mut Ctx, count: usize) {
        let assets = self.tokens.stock.selected_group().map(|group| group.offer(count)).unwrap_or_default();
        if !assets.is_empty() {
            self.trading.model.offer_tokens(assets);
            self.apply_trade_outputs(ctx);
        }
    }

    pub(super) fn show_tokens_tab(&mut self, ctx: &mut Ctx, shown: bool) {
        let shown = shown && trading_enabled(ctx);
        if let Some(view) = self.view.as_mut() {
            view.window.show(Category::Collectibles.name(), shown);
            view.window.arrange();
        }
        if !shown && self.current() == Category::Collectibles {
            self.reset_unseen(ctx, Category::Collectibles);
            self.show_category(ctx, Category::Furni);
        }
    }

    pub(super) fn hide_tokens_from_furni(&mut self, ctx: &Ctx, trading: bool) {
        let shown = !(trading && trading_enabled(ctx));
        if std::mem::replace(&mut self.filter.showing_nfts, shown) != shown {
            self.apply_furni_filter(ctx);
        }
    }
}
