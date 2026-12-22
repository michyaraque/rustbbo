use proto::messages::{
    CollectibleItem, GetCollectibleMintTokens, GetCollectibleMintableItemTypes, GetCollectibleMintingEnabled, GetMintTokenOffers, MintItem,
    MintTokenOffer, MintableItem, MintableKind, Wallet,
};

use super::cells::{Cells, Face, Mark, Palette};
use super::nodes;
use super::stage::{Slots, Stage, notify, text, with_catalogue};
use crate::collectibles::names::{CLOTHING, FLOOR_ITEM, WALL_ITEM, item_name};
use crate::collectibles::preview::{ProductPreview, icon};
use crate::collectibles::purchase::CollectiblePurchase;
use crate::engine::browser;
use crate::host::{Alert, AlertKind, ConfirmAction, Ctx, Event, State};
use crate::imaging::turning::{LOADING, LOADING_SPEED, STAR, STAR_SPEED, Turning};
use crate::session::activity_points::SILVER;
use crate::session::owned_furni::FurniKind;
use crate::windows::view_panel::{friendly, has};

pub const CONTAINER: &str = "mintingContainer";
pub const OFFER_MENU: &str = "stamps_purchase_dropdown";
const PREVIEW_SLOT: &str = "mint_preview";
const GRID: &str = "itemgrid_inventory";
const CELL: &str = "mintable:";
const COLLECT: &str = "collect_button";
const BUY: &str = "silver_buy_button";
const CREATE_WALLET_URL: &str = "nft.wallet.create.url";
const WALLET_SETTINGS_URL: &str = "web.settings.wallet.relativeUrl";
const BAR_INTERVAL: f64 = 1.0;
const FRIENDLY_THRESHOLD: f64 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Awaited {
    wallets: bool,
    furni: bool,
    items: bool,
    enabled: bool,
    tokens: bool,
}

impl Awaited {
    fn nothing(self) -> bool {
        !(self.wallets || self.furni || self.items || self.enabled || self.tokens)
    }
}

pub struct Minting {
    cells: Cells,
    preview: ProductPreview,
    star: Turning,
    loading: Turning,
    awaited: Awaited,
    ready: bool,
    items: Vec<MintableItem>,
    amounts: Vec<usize>,
    populated: bool,
    enabled: bool,
    tokens: i32,
    offers: Vec<MintTokenOffer>,
    minting: bool,
    wallet: Option<Wallet>,
    elapsed: f64,
    counted: Option<u32>,
}

fn product(item: &MintableItem) -> CollectibleItem {
    let product_type = match item.kind {
        MintableKind::Floor => FLOOR_ITEM,
        MintableKind::Wall => WALL_ITEM,
        MintableKind::Clothing => CLOTHING,
    };
    CollectibleItem { product_type, item_type_id: item.type_id.to_string(), ..CollectibleItem::default() }
}

fn owned<'a>(state: &'a State, item: &MintableItem) -> &'a [i32] {
    match item.kind {
        MintableKind::Floor => state.owned_furni.items(FurniKind { type_id: item.type_id, wall: false }),
        MintableKind::Wall => state.owned_furni.items(FurniKind { type_id: item.type_id, wall: true }),
        MintableKind::Clothing => &[],
    }
}

fn amount_face(item: &MintableItem, amount: usize) -> Face {
    let (caption, mark) = amount_mark(amount);
    Face { product: icon(&product(item)), caption, palette: Palette::Missing, mark }
}

fn amount_mark(amount: usize) -> (String, Mark) {
    let caption = if amount > 0 { format!("x{amount}") } else { "-".into() };
    (caption, Mark::Amount { owned: amount > 0 })
}

fn time_share(item: &MintableItem, now_ms: i64) -> Option<f64> {
    if item.start <= 0 || item.end <= 0 {
        return None;
    }
    let (start, end) = (i64::from(item.start) * 1000, i64::from(item.end) * 1000);
    Some(((end - now_ms).max(0) as f64 / (end - start) as f64).clamp(0.0, 1.0))
}

fn expired(item: &MintableItem, now_ms: i64) -> bool {
    i64::from(item.end) * 1000 < now_ms
}

impl Minting {
    pub fn new(ctx: &mut Ctx, stage: &mut Stage) -> Option<Self> {
        let root = stage.root()?;
        let cells = Cells::new(root, GRID, CELL)?;
        let mut star = Turning::new(STAR, STAR_SPEED);
        let mut loading = Turning::new(LOADING, LOADING_SPEED);
        star.attach(root);
        loading.attach(root);
        ProductPreview::prepare(root, PREVIEW_SLOT);
        let mut preview = ProductPreview::new(PREVIEW_SLOT);
        preview.show_placeholder(root);
        nodes::enable(root, BUY, false);
        stage.set_ready(false);
        ctx.post(&GetCollectibleMintableItemTypes);
        ctx.post(&GetCollectibleMintingEnabled);
        ctx.post(&GetMintTokenOffers);
        if !ctx.state.owned_furni.is_listed() {
            ctx.state.owned_furni.watch();
        }
        Some(Self {
            cells,
            preview,
            star,
            loading,
            awaited: Awaited { wallets: true, furni: true, items: true, enabled: true, tokens: false },
            ready: false,
            items: Vec::new(),
            amounts: Vec::new(),
            populated: false,
            enabled: false,
            tokens: 0,
            offers: Vec::new(),
            minting: false,
            wallet: None,
            elapsed: 0.0,
            counted: None,
        })
    }

    pub fn use_wallet(&mut self, ctx: &mut Ctx, stage: &mut Stage, wallet: Option<&Wallet>) {
        self.awaited.wallets = false;
        self.wallet = wallet.cloned();
        if let Some(wallet) = wallet {
            self.awaited.tokens = true;
            ctx.post(&GetCollectibleMintTokens(wallet.clone()));
        }
        self.update_ready(ctx.state, stage);
        stage.change(|root| {
            nodes::show(root, "stamp_purchasing_container", wallet.is_some());
            nodes::show(root, "no_wallet_container", wallet.is_none());
        });
    }

    pub fn receive_tokens(&mut self, ctx: &mut Ctx, stage: &mut Stage, tokens: i32) {
        self.awaited.tokens = false;
        self.tokens = tokens;
        stage.change(|root| nodes::caption(root, "mint_token_balance", tokens.to_string()));
        self.update_ready(ctx.state, stage);
    }

    pub fn receive_enabled(&mut self, ctx: &mut Ctx, stage: &mut Stage, enabled: bool) {
        self.awaited.enabled = false;
        self.enabled = enabled;
        self.update_ready(ctx.state, stage);
    }

    pub fn receive_items(&mut self, ctx: &mut Ctx, stage: &mut Stage, items: Vec<MintableItem>) {
        self.awaited.items = false;
        if !self.populated {
            self.items = items;
        }
        self.update_ready(ctx.state, stage);
    }

    pub fn receive_offers(&mut self, state: &mut State, stage: &mut Stage, offers: Vec<MintTokenOffer>) {
        self.offers = offers;
        let amounts: Vec<String> = self.offers.iter().map(|offer| offer.tokens.to_string()).collect();
        let any = !amounts.is_empty();
        stage.with(|root| root.find_mut(OFFER_MENU).map(|menu| ui::dropmenu::populate(menu, amounts)));
        if any {
            self.choose_offer(state, stage, 0);
        }
    }

    pub fn choose_offer(&mut self, state: &mut State, stage: &mut Stage, index: usize) {
        stage.with(|root| root.find_mut(OFFER_MENU).map(|menu| ui::dropmenu::select(menu, index)));
        let Some(offer) = self.offers.get(index) else { return };
        let affordable = offer.silver <= state.wallet.points(SILVER);
        stage.change(|root| {
            nodes::caption(root, "silver_cost_text", offer.silver.to_string());
            nodes::enable(root, BUY, affordable);
        });
    }

    fn update_ready(&mut self, state: &mut State, stage: &mut Stage) {
        let ready = self.awaited.nothing();
        if ready {
            if !self.ready && !self.populated {
                self.populate(state, stage);
            } else {
                self.reload(state, stage);
            }
        }
        self.ready = ready;
        stage.set_ready(ready);
    }

    fn populate(&mut self, state: &mut State, stage: &mut Stage) {
        self.amounts = self.items.iter().map(|item| owned(state, item).len()).collect();
        self.cells.fill(self.items.iter().zip(&self.amounts).map(|(item, &amount)| amount_face(item, amount)).collect());
        self.populated = true;
        let any = !self.items.is_empty();
        if any {
            self.select(state, stage, 0);
        }
        stage.change(|root| nodes::show(root, "preview_container", any));
    }

    fn select(&mut self, state: &mut State, stage: &mut Stage, index: usize) {
        let cells = &mut self.cells;
        stage.with(|root| cells.select(root, Some(index)));
        self.reload(state, stage);
    }

    fn selected(&self) -> Option<(MintableItem, usize)> {
        let index = self.cells.selected()?;
        Some((*self.items.get(index)?, *self.amounts.get(index)?))
    }

    fn reload(&mut self, state: &mut State, stage: &mut Stage) {
        let (Some((item, amount)), Some(boot)) = (self.selected(), state.boot.as_ref()) else { return };
        let shown = product(&item);
        let title = item_name(&boot.gamedata, &shown);
        let locked = text(state, if item.region_locked { "shop.minting.region_locked" } else { "shop.minting.region_unlocked" });
        let blocked = self.wallet.is_none()
            || amount == 0
            || self.tokens < item.price
            || expired(&item, platform::clock::unix_millis())
            || !self.enabled
            || self.minting;
        let preview = &mut self.preview;
        stage.change(|root| {
            preview.show(root, state, &shown);
            nodes::caption(root, "preview_furni_name", title);
            nodes::caption(root, "stamp_pricing", item.price.to_string());
            nodes::show(root, "no_furni_notify", amount == 0);
            nodes::show(root, "mint_lock_closed_icon", item.region_locked);
            nodes::show(root, "mint_lock_open_icon", !item.region_locked);
            nodes::enable(root, COLLECT, !blocked);
        });
        stage.html(state, "mint_lock_text", "mint_lock", &locked);
        self.update_bar(state, stage);
    }

    fn update_bar(&mut self, state: &mut State, stage: &mut Stage) {
        self.elapsed = 0.0;
        let Some((item, _)) = self.selected() else { return };
        let now = platform::clock::unix_millis();
        let Some(share) = time_share(&item, now) else { return };
        let over = share <= 0.0;
        let caption = if over {
            text(state, "shop.minting.time_ended")
        } else {
            let left = (i64::from(item.end) * 1000 - now).max(0) as f64 / 1000.0;
            format!("{}: {}", text(state, "shop.minting.time_left"), friendly(state, left, "", FRIENDLY_THRESHOLD))
        };
        stage.change(|root| {
            let width = (f64::from(nodes::width(root, "progress_padded_bar")) * share).floor() as i32;
            nodes::set_width(root, "progress_bar_top", width);
            nodes::set_width(root, "progress_bar_bottom", width);
            nodes::caption(root, "progress_bar_text", caption);
            if over {
                nodes::enable(root, COLLECT, false);
            }
        });
    }

    fn ask_to_collect(ctx: &mut Ctx, stage: &mut Stage) {
        stage.with(|root| nodes::enable(root, COLLECT, false));
        ctx.emit(Event::Alert(Alert {
            kind: AlertKind::ConfirmThen(ConfirmAction::MintCollectible),
            title: "${shop.minting.confirm.title}".into(),
            summary: "${shop.minting.confirm.description}".into(),
        }));
    }

    pub fn collect(&mut self, ctx: &mut Ctx, stage: &mut Stage) {
        let (Some((item, _)), Some(wallet)) = (self.selected(), self.wallet.clone()) else { return };
        let Some(&item_id) = owned(ctx.state, &item).first() else { return };
        self.minting = true;
        ctx.post(&MintItem { item_id, wallet });
        self.reload(ctx.state, stage);
    }

    pub fn cancel_collect(&mut self, state: &mut State, stage: &mut Stage) {
        self.reload(state, stage);
    }

    pub fn finish_minting(&mut self, ctx: &mut Ctx, stage: &mut Stage, minted: bool) {
        notify(ctx, text(ctx.state, if minted { "shop.minting.success" } else { "shop.minting.failed" }));
        self.minting = false;
        self.reload(ctx.state, stage);
    }

    fn buy_tokens(&self, ctx: &mut Ctx, stage: &mut Stage) {
        let index = stage.with(|root| root.find(OFFER_MENU).and_then(ui::dropmenu::selection)).flatten();
        let (Some(offer), Some(wallet)) = (index.and_then(|index| self.offers.get(index)), self.wallet.clone()) else { return };
        ctx.emit(Event::BuyCollectible(Box::new(CollectiblePurchase::Tokens { offer: offer.clone(), wallet })));
    }

    pub fn click(&mut self, ctx: &mut Ctx, stage: &mut Stage, path: &[String]) {
        if has(path, COLLECT) {
            Self::ask_to_collect(ctx, stage);
        } else if has(path, BUY) {
            self.buy_tokens(ctx, stage);
        } else if let Some(page) = [("create_wallet_button", CREATE_WALLET_URL), ("more_info_button", WALLET_SETTINGS_URL)]
            .into_iter()
            .find_map(|(button, page)| has(path, button).then_some(page))
        {
            if let Some(boot) = ctx.state.boot.as_ref() {
                browser::open_site_page(&boot.gamedata.variables, page);
            }
        } else if let Some(index) = self.cells.index_of(path) {
            self.select(ctx.state, stage, index);
        }
    }

    pub fn hover(&mut self, stage: &mut Stage, path: &[String]) {
        let cells = &mut self.cells;
        stage.with(|root| cells.hover(root, cells.index_of(path)));
    }

    fn follow_inventory(&mut self, state: &mut State, stage: &mut Stage) {
        if state.owned_furni.is_unwatched() {
            state.owned_furni.watch();
        }
        if self.awaited.furni {
            if state.owned_furni.is_listed() {
                self.awaited.furni = false;
                self.update_ready(state, stage);
            }
            return;
        }
        let revision = state.owned_furni.revision();
        if !self.ready || !state.owned_furni.is_listed() || self.counted == Some(revision) {
            return;
        }
        self.counted = Some(revision);
        let mut selected_changed = false;
        for (index, item) in self.items.iter().enumerate() {
            let amount = owned(state, item).len();
            if self.amounts[index] != amount {
                self.amounts[index] = amount;
                let (caption, mark) = amount_mark(amount);
                self.cells.recaption(index, caption, mark);
                selected_changed |= self.cells.selected() == Some(index);
            }
        }
        if selected_changed {
            self.reload(state, stage);
        }
    }

    pub fn draw(&mut self, state: &mut State, stage: &mut Stage, elapsed: f64, now_ms: f64) {
        self.follow_inventory(state, stage);
        if !self.ready {
            return self.loading.advance(state, elapsed);
        }
        self.star.advance(state, elapsed);
        self.elapsed += elapsed;
        if self.elapsed >= BAR_INTERVAL {
            self.update_bar(state, stage);
        }
        let cells = &mut self.cells;
        let rebuilt = with_catalogue(state, |catalogue| stage.with(|root| cells.refresh(root, catalogue)));
        if rebuilt.flatten() == Some(true) {
            stage.panel.resettle();
        }
        self.cells.draw(state);
        self.preview.draw(state, now_ms);
    }

    pub fn slots<'a>(&'a self, slots: &mut Slots<'a>) {
        if self.ready {
            slots.extend([self.star.bitmap(), (self.preview.slot(), self.preview.quads())]);
            slots.extend(self.cells.bitmaps());
        } else {
            slots.push(self.loading.bitmap());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mint_period_runs_out() {
        let item = MintableItem { start: 100, end: 200, ..MintableItem::default() };
        assert_eq!(time_share(&item, 150_000), Some(0.5));
        assert_eq!((time_share(&item, 250_000), expired(&item, 250_000)), (Some(0.0), true));
        assert_eq!(time_share(&MintableItem { start: 0, ..item }, 0), None);
        assert!(!expired(&item, 200_000));
    }

    #[test]
    fn furni_that_is_not_owned_shows_a_dash() {
        assert_eq!(amount_mark(0), ("-".into(), Mark::Amount { owned: false }));
        assert_eq!(amount_mark(3), ("x3".into(), Mark::Amount { owned: true }));
    }
}
