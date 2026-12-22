mod chart;
mod confirm;
mod draw;
mod input;
mod offer;
mod own;
pub mod pages;
mod private;
mod public;
mod row;

use assets::gamedata::Gamedata;
use proto::messages::{
    BuyMarketplaceOffer, BuyNftMarketplaceOffer, CancelAllMarketplaceOffers, CancelledOffers,
    ClearMarketplaceOwnHistory, GetMarketplaceConfiguration, GetMarketplaceItemStats, GetMarketplaceOffers, GetMarketplaceOwnOffers,
    GetNftMarketplaceItemStats, MarketplaceBuyOfferResult, MarketplaceCancelOfferResult, MarketplaceConfiguration, MarketplaceItemStats,
    MarketplaceOffers, MarketplaceOwnOffers, NftMarketplaceBuyOfferResult, PrivateMarketplaceBuyOfferResult, PrivateMarketplaceOffers,
};
use proto::wire::Reader;
use render::Quad;
use ui::window::Window;

use self::confirm::{ConfirmKind, MarketConfirm, Purpose};
use self::offer::MarketOffer;
use self::own::OwnWidget;
use self::pages::{Direction, PRIVATE_LAYOUT, private_page};
use self::private::PrivateWidget;
use self::public::PublicWidget;
use super::product::alert;
use crate::session::activity_points::EMERALD;
use crate::content::UiContent;
use crate::imaging::item_overlay::Overlays;
use crate::windows::dropdown::DropPopup;
use crate::host::{AlertKind, ConfirmAction, Ctx, Event, Focus};

pub use self::pages::{has_layout, insert_private_pages, is_navigable};

const PUBLIC_LAYOUT: &str = "marketplace";
const OWN_LAYOUT: &str = "marketplace_own_items";
const OPEN: i32 = 1;
const SOLD: i32 = 2;
const EXPIRED: i32 = 3;
const FAILED_TOPIC: &str = "${catalog.marketplace.operation_failed.topic}";
const PACKETS: [&str; 14] = [
    "MarketplaceConfiguration",
    "MarketPlaceOffers",
    "MarketPlaceOwnOffers",
    "MarketplaceBuyOfferResult",
    "MarketplaceCancelOfferResult",
    "MarketplaceCancelAllOffersResult",
    "MarketplaceClearOwnHistoryResult",
    "MarketplaceItemStats",
    "NftMarketplaceItemStats",
    "NftMarketplaceBuyOfferResult",
    "PrivateMarketplaceOffersReceived",
    "PrivateMarketplaceOffersSent",
    "PrivateMarketplaceBuyOfferResult",
    "PrivateMarketplaceCancelOffersResult",
];

pub fn packets() -> &'static [&'static str] {
    &PACKETS
}

pub fn is_market_layout(code: &str) -> bool {
    [PUBLIC_LAYOUT, OWN_LAYOUT, PRIVATE_LAYOUT].contains(&code)
}

enum Widget {
    Public(PublicWidget),
    Own(OwnWidget),
    Private(Box<PrivateWidget>),
}

pub struct Env<'a> {
    pub gamedata: &'a Gamedata,
    pub ui: &'a UiContent,
    pub safety_locked: bool,
    pub overlays: Option<&'a Overlays>,
}

pub struct Market {
    configured: bool,
    average_period: i32,
    offers: Option<Vec<MarketOffer>>,
    awaiting: bool,
    total: i32,
    own: Option<Vec<MarketOffer>>,
    own_category: i32,
    pending_clear: i32,
    stats: Option<MarketplaceItemStats>,
    stats_for: (i32, i32),
    stats_product: Option<String>,
    search: GetMarketplaceOffers,
    widget: Option<Widget>,
    confirm: Option<MarketConfirm>,
    popup: Option<DropPopup>,
    slots: Vec<(String, Vec<Quad>)>,
    confirm_image: Vec<Quad>,
    chart: public::ChartImage,
    pub changed: bool,
}

impl Default for Market {
    fn default() -> Self {
        Self {
            configured: false,
            average_period: -1,
            offers: None,
            awaiting: false,
            total: 0,
            own: None,
            own_category: OPEN,
            pending_clear: 0,
            stats: None,
            stats_for: (0, 0),
            stats_product: None,
            search: GetMarketplaceOffers {
                min_price: 0,
                max_price: 0,
                query: String::new(),
                sort: -1,
                combine_uniques: true,
                source: Default::default(),
            },
            widget: None,
            confirm: None,
            popup: None,
            slots: Vec::new(),
            confirm_image: Vec::new(),
            chart: public::ChartImage::default(),
            changed: false,
        }
    }
}

fn env<'a>(ctx: &'a Ctx) -> Option<Env<'a>> {
    let boot = ctx.state.boot.as_ref()?;
    Some(Env {
        gamedata: &boot.gamedata,
        ui: &boot.content.ui,
        safety_locked: ctx.state.me.as_ref().is_some_and(|m| m.account_safety_locked),
        overlays: ctx.state.item_overlays.as_deref(),
    })
}

fn not_enough_credits(ctx: &mut Ctx) {
    ctx.emit(alert(AlertKind::Confirm, "${catalog.alert.notenough.title}", "${catalog.alert.notenough.credits.description}"));
}

impl Market {
    pub fn open(&mut self, ctx: &mut Ctx, code: &str, page_id: i32, window: &mut Window) {
        self.close(ctx);
        if !is_market_layout(code) {
            return;
        }
        if !self.configured {
            self.configured = true;
            ctx.post(&GetMarketplaceConfiguration);
        }
        let boot = ctx.state.boot.clone();
        let Some(boot) = boot else { return };
        let layouts = &boot.content.ui.catalog.market;
        let texts = &boot.gamedata.texts;
        self.widget = match code {
            PUBLIC_LAYOUT => {
                let mut widget = PublicWidget::new();
                if let Some(request) = widget.open(window, layouts, texts) {
                    self.search_offers(ctx, window, request);
                }
                Some(Widget::Public(widget))
            }
            OWN_LAYOUT => {
                let widget = OwnWidget::open(window, texts);
                self.request_own(ctx, OPEN);
                widget.map(Widget::Own)
            }
            _ => {
                let direction = private_page(page_id).map(|p| p.direction);
                direction.and_then(|d| PrivateWidget::open(window, layouts, texts, d)).map(|mut widget| {
                    widget.request(ctx, window);
                    Widget::Private(Box::new(widget))
                })
            }
        };
        self.changed = true;
    }

    pub fn close(&mut self, ctx: &mut Ctx) {
        self.widget = None;
        self.popup = None;
        self.chart.release(&mut ctx.state.assets);
        if ctx.state.focus.as_ref().is_some_and(|f| f.owner == super::NAME && f.field.starts_with(FIELD_PREFIX)) {
            ctx.state.focus = None;
        }
    }

    fn request_offers(&mut self, ctx: &mut Ctx, request: GetMarketplaceOffers) {
        ctx.post(&request);
        self.awaiting = true;
        self.search = request;
    }

    fn search_offers(&mut self, ctx: &mut Ctx, window: &mut Window, mut request: GetMarketplaceOffers) {
        if let Some(query) = ctx.state.boot.as_ref().and_then(|boot| public::corrected(&boot.gamedata, &request.query)) {
            window.caption(public::SEARCH_INPUT, query.clone());
            if let Some(focus) = ctx.state.focus.as_mut().filter(|f| f.owner == super::NAME && f.field == SEARCH_FIELD) {
                *focus = self::focus(SEARCH_FIELD, &query);
            }
            request.query = query;
        }
        self.request_offers(ctx, request);
    }

    fn refresh_offers(&mut self, ctx: &mut Ctx) {
        let request = self.search.clone();
        self.request_offers(ctx, request);
    }

    pub fn mark_loading(&self, window: &mut Window) {
        if let Some(list) = window.node_mut(public::LIST).filter(|n| n.is_loading() != self.awaiting) {
            list.set_loading(self.awaiting);
        }
    }

    fn request_own(&mut self, ctx: &mut Ctx, category: i32) {
        self.own_category = category;
        ctx.post(&GetMarketplaceOwnOffers(category));
    }

    fn request_stats(&mut self, ctx: &mut Ctx, offer: &MarketOffer, gamedata: &Gamedata) {
        if let Some(code) = offer.item.product_code() {
            self.stats_product = Some(code.to_string());
            ctx.post(&GetNftMarketplaceItemStats(code.to_string()));
            return;
        }
        self.stats_product = None;
        self.stats_for = (offer.stats_category(), offer.furni_id);
        let extra = offer.is_poster(gamedata).then(|| offer.item.extra().to_string());
        ctx.post(&GetMarketplaceItemStats { category: self.stats_for.0, type_id: offer.furni_id, extra });
    }

    fn buy_offer(&mut self, ctx: &mut Ctx, offer_id: i32) {
        let Some(offer) = self.offers.as_ref().and_then(|o| o.iter().find(|o| o.offer_id == offer_id)).cloned() else { return };
        if offer.is_nft() {
            if ctx.state.wallet.points(EMERALD) < offer.price {
                ctx.emit(alert(
                    AlertKind::Alert,
                    "${catalog.alert.notenough.emeralds.title}",
                    "${catalog.alert.notenough.emeralds.description}",
                ));
                return;
            }
        } else if ctx.state.wallet.credits < offer.price {
            not_enough_credits(ctx);
            return;
        }
        self.show_confirmation(ctx, ConfirmKind::Buy, offer, Purpose::Public);
    }

    fn show_confirmation(&mut self, ctx: &mut Ctx, kind: ConfirmKind, offer: MarketOffer, purpose: Purpose) {
        let Some(env) = env(ctx) else { return };
        let screen = ctx.state.screen.size();
        self.confirm = Some(MarketConfirm::new(&env, kind, offer, purpose, self.average_period, screen));
    }

    fn notify(&mut self, ctx: &mut Ctx, window: &mut Window) {
        let Some(env) = env(ctx) else { return };
        match self.widget.as_mut() {
            Some(Widget::Public(w)) => w.list_updated(window, &env, self.offers.as_deref(), self.total),
            Some(Widget::Own(w)) => w.list_updated(window, &env, self.own.as_deref()),
            _ => {}
        }
        self.changed = true;
    }

    fn remove_ids(&mut self, ctx: &mut Ctx, window: &mut Window, ids: &[i32]) {
        let Some(env) = env(ctx) else { return };
        if let Some(Widget::Own(w)) = self.widget.as_mut() {
            w.remove_ids(window, &env, ids, self.own.as_ref().map_or(0, Vec::len));
            self.changed = true;
        }
    }

    pub fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader, window: &mut Window) {
        match name {
            "MarketplaceConfiguration" => {
                if let Ok(config) = MarketplaceConfiguration::parse(r) {
                    self.average_period = config.average_price_period;
                }
            }
            "MarketPlaceOffers" => {
                let Ok(list) = MarketplaceOffers::parse(r) else { return };
                self.offers = Some(list.offers.iter().map(MarketOffer::from).collect());
                self.awaiting = false;
                self.total = list.total;
                self.notify(ctx, window);
            }
            "MarketPlaceOwnOffers" => {
                let Ok(list) = MarketplaceOwnOffers::parse(r) else { return };
                self.own = Some(list.offers.iter().map(MarketOffer::from).collect());
                self.notify(ctx, window);
            }
            "MarketplaceBuyOfferResult" => {
                if let Ok(result) = MarketplaceBuyOfferResult::parse(r) {
                    self.on_buy_result(ctx, window, result);
                }
            }
            "MarketplaceCancelOfferResult" => {
                let Ok(result) = MarketplaceCancelOfferResult::parse(r) else { return };
                if result.success {
                    if let Some(own) = self.own.as_mut() {
                        own.retain(|o| o.offer_id != result.offer_id);
                    }
                    self.remove_ids(ctx, window, &[result.offer_id]);
                } else {
                    ctx.emit(alert(AlertKind::Alert, FAILED_TOPIC, "${catalog.marketplace.cancel_failed}"));
                }
            }
            "MarketplaceCancelAllOffersResult" => {
                let Ok(result) = CancelledOffers::parse(r) else { return };
                if result.success {
                    let mut removed = Vec::new();
                    if let Some(own) = self.own.as_mut() {
                        for id in &result.offer_ids {
                            if let Some(at) = own.iter().position(|o| o.offer_id == *id) {
                                own.remove(at);
                                removed.push(*id);
                            }
                        }
                    }
                    self.remove_ids(ctx, window, &removed);
                } else {
                    ctx.emit(alert(AlertKind::Alert, FAILED_TOPIC, "${shop.marketplace.recall.failed}"));
                }
            }
            "MarketplaceClearOwnHistoryResult" => {
                let success = r.bool().unwrap_or(false);
                let pending = std::mem::take(&mut self.pending_clear);
                if !success {
                    ctx.emit(alert(AlertKind::Alert, FAILED_TOPIC, "${shop.marketplace.mark.as.seen.failed}"));
                    return;
                }
                if pending != self.own_category {
                    return;
                }
                let Some(own) = self.own.as_mut() else { return };
                let ids: Vec<i32> = own.drain(..).map(|o| o.offer_id).collect();
                self.remove_ids(ctx, window, &ids);
            }
            "MarketplaceItemStats" => {
                let Ok(stats) = MarketplaceItemStats::parse(r) else { return };
                if stats.furni == Some(self.stats_for) {
                    self.stats = Some(stats);
                    self.update_stats(ctx, window);
                }
            }
            "NftMarketplaceItemStats" => {
                let Ok(stats) = MarketplaceItemStats::parse_nft(r) else { return };
                if self.stats_product.is_some() {
                    self.stats = Some(stats);
                    self.update_stats(ctx, window);
                }
            }
            "NftMarketplaceBuyOfferResult" => {
                let Ok(result) = NftMarketplaceBuyOfferResult::parse(r) else { return };
                match result.result.as_str() {
                    "SUCCESS" => self.refresh_offers(ctx),
                    "NOT_ENOUGH_EMERALDS" => ctx.emit(alert(
                        AlertKind::Alert,
                        "${catalog.alert.notenough.emeralds.title}",
                        "${catalog.alert.notenough.emeralds.description}",
                    )),
                    _ => ctx.emit(alert(AlertKind::Alert, FAILED_TOPIC, "${catalog.marketplace.nft_purchase_failed}")),
                }
            }
            "PrivateMarketplaceOffersReceived" | "PrivateMarketplaceOffersSent" => {
                let Ok(list) = PrivateMarketplaceOffers::parse(r) else { return };
                let direction = if name.ends_with("Received") { Direction::Received } else { Direction::Sent };
                if let Some(Widget::Private(w)) = self.widget.as_mut()
                    && let Some(mut r) = private::render_ctx(ctx)
                {
                    w.set_offers(window, &mut r, direction, list.0);
                    self.changed = true;
                }
            }
            "PrivateMarketplaceBuyOfferResult" => {
                let Ok(result) = PrivateMarketplaceBuyOfferResult::parse(r) else { return };
                if let Some(Widget::Private(w)) = self.widget.as_mut() {
                    w.on_buy_result(ctx, window, result.result, result.offer_id);
                    self.changed = true;
                } else if result.result == 4 {
                    not_enough_credits(ctx);
                }
            }
            "PrivateMarketplaceCancelOffersResult" => {
                let Ok(result) = CancelledOffers::parse(r) else { return };
                if let Some(Widget::Private(w)) = self.widget.as_mut() {
                    w.on_cancel_result(ctx, window, result.success, &result.offer_ids);
                    self.changed = true;
                }
            }
            _ => {}
        }
    }

    fn on_buy_result(&mut self, ctx: &mut Ctx, window: &mut Window, result: MarketplaceBuyOfferResult) {
        match result.result {
            1 => self.refresh_offers(ctx),
            2 => {
                if let Some(offers) = self.offers.as_mut() {
                    offers.retain(|o| o.offer_id != result.requested_offer_id);
                }
                self.notify(ctx, window);
                ctx.emit(alert(AlertKind::Alert, "${catalog.marketplace.not_available_title}", "${catalog.marketplace.not_available_header}"));
            }
            3 => {
                let mut changed = None;
                if let Some(offers) = self.offers.as_mut()
                    && let Some(at) = offers.iter().position(|o| o.offer_id == result.requested_offer_id)
                {
                    let mut offer = offers.remove(at);
                    offer.offer_id = result.offer_id;
                    offer.price = result.new_price;
                    offer.offer_count -= 1;
                    offers.retain(|o| o.offer_id != offer.offer_id);
                    offers.push(offer.clone());
                    changed = Some(offer);
                }
                if let Some(offer) = changed {
                    self.show_confirmation(ctx, ConfirmKind::PriceChanged, offer, Purpose::Public);
                }
                self.notify(ctx, window);
            }
            4 => ctx.emit(alert(AlertKind::Alert, "${catalog.alert.notenough.title}", "${catalog.alert.notenough.credits.description}")),
            _ => {}
        }
    }

    fn update_stats(&mut self, ctx: &mut Ctx, window: &mut Window) {
        let (Some(stats), Some(Widget::Public(w))) = (self.stats.as_ref(), self.widget.as_mut()) else { return };
        let boot = ctx.state.boot.clone();
        let Some(boot) = boot else { return };
        w.update_stats(window, &boot, &mut ctx.state.text, &mut ctx.state.assets, stats, &mut self.chart);
        self.changed = true;
    }

    pub fn confirmed(&mut self, ctx: &mut Ctx, action: ConfirmAction, window: &mut Window) {
        match action {
            ConfirmAction::MarketplaceRecallAll => ctx.post(&CancelAllMarketplaceOffers),
            ConfirmAction::MarketplaceMarkAsSeen(category) => {
                if category == SOLD || category == EXPIRED {
                    self.pending_clear = category;
                    ctx.post(&ClearMarketplaceOwnHistory(category));
                }
            }
            ConfirmAction::PrivateMarketplaceRecall(target) => {
                if let Some(Widget::Private(w)) = self.widget.as_mut() {
                    w.recall_confirmed(ctx, window, target);
                    self.changed = true;
                }
            }
            _ => {}
        }
    }

    fn confirm_buy(&mut self, ctx: &mut Ctx, window: &mut Window) {
        let Some(confirm) = self.confirm.take() else { return };
        match confirm.purpose {
            Purpose::Public => match confirm.offer.item.product_code() {
                Some(code) => ctx.post(&BuyNftMarketplaceOffer { product_code: code.to_string(), price: confirm.offer.price }),
                None if !confirm.offer.is_nft() => ctx.post(&BuyMarketplaceOffer(confirm.offer.offer_id)),
                None => {}
            },
            Purpose::Private => {
                if let Some(Widget::Private(w)) = self.widget.as_mut() {
                    w.buy_confirmed(ctx, window, confirm.offer.offer_id);
                    self.changed = true;
                }
            }
        }
    }
}

pub const FIELD_PREFIX: &str = "market_";
pub const SEARCH_FIELD: &str = "market_search";
pub const MIN_FIELD: &str = "market_min";
pub const MAX_FIELD: &str = "market_max";
pub const OWN_SEARCH_FIELD: &str = "market_own_search";
pub const PRIVATE_SEARCH_FIELD: &str = "market_private_search";

pub fn focus(field: &'static str, text: &str) -> Focus {
    Focus::new(super::NAME, field, text)
}

pub fn emit_confirm(ctx: &mut Ctx, title: String, summary: String, action: ConfirmAction) {
    ctx.emit(Event::Alert(crate::host::Alert { kind: AlertKind::ConfirmThen(action), title, summary }));
}
