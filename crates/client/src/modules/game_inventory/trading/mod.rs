pub(super) mod frame;
pub(super) mod model;
pub(super) mod name_scam;
pub(super) mod offer;
pub(super) mod popup;
mod session;
pub(super) mod tokens;
pub(super) mod view;

use ahash::{AHashMap, AHashSet};
use proto::messages::{
    AcceptTrading, AddItemToTrade, AddItemsToTrade, AddNftToTrade, CloseTrading, ConfirmAcceptTrading, ConfirmDeclineTrading,
    RemoveItemFromTrade, RemoveNftFromTrade, SilverFee, UnacceptTrading,
};
use render::Quad;
use room::furni::GuildData;
use ui::layout::Node;
use ui::window::Window;

use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::windows::html_labels::HtmlLabels;
use super::collectibles::thumb::TokenThumb;
use self::model::{Offered, Output, Request, TradeAlert, TradingModel};
use self::view::{Cells, CoinThumb, Side, Texts};
use crate::host::{Alert, AlertKind, Ctx, Event};
use crate::imaging::product_icon::{Catalogue, ProductIcons};
use crate::session::activity_points::SILVER;
use crate::session::notification::{Notification, NotificationIcon, NotificationStyle};

pub const PACKETS: [&str; 14] = [
    "TradingOpen",
    "TradeOpenFailed",
    "TradingNotOpen",
    "TradingNoSuchItem",
    "TradingItemList",
    "TradingAccept",
    "TradingClose",
    "TradingConfirmation",
    "TradingCompleted",
    "TradingOtherNotAllowed",
    "TradingYouAreNotAllowed",
    "TradeNftAssets",
    "TradeSilverFee",
    "TradeSilverSet",
];
pub const COUNT_FIELD: &str = "offertotrade_cnt";
const WARNING_ENABLED: &str = "trading.warning.enabled";
const COMMIT_ERROR_ENABLED: &str = "trading.commiterror.enabled";
const PROGRESS: &str = "silver_progress_html";
const STAMP_ICON: &str = "icon_curator_stamp_large_png";
const TITLE: &str = "${inventory.trading.notification.title}";

#[derive(Default)]
pub struct Trading {
    pub model: TradingModel,
    full: Option<Node>,
    minimized: Option<Node>,
    pub sub_view: bool,
    shown_minimized: bool,
    tabs_disabled: bool,
    was_visible: bool,
    pub count: String,
    locked: AHashSet<i32>,
    icons: AHashMap<(i32, bool, GuildData), Vec<Quad>>,
    slots: Vec<(String, (i32, bool, GuildData))>,
    thumbs: Option<(CoinThumb, TokenThumb)>,
    token_icons: ProductIcons,
    progress: HtmlLabels,
    pub(super) popup: popup::ItemPopup,
    pub(super) scam: name_scam::NameScam,
}

impl Trading {
    pub(super) fn draw_progress(&mut self, window: &Window, text: &mut TextCache) {
        self.progress.draw(window, text);
    }

    fn show_progress(&mut self, full: &mut Node, model: &TradingModel, ui: &UiContent, text: &mut TextCache) {
        let (total, required) = (model.silver.total(), model.silver.required);
        let color = if required <= total { "000000" } else { "AC232A" };
        if let Some(label) = full.find_mut(PROGRESS) {
            self.progress.attach(label, PROGRESS, &format!("<font color=\"#{color}\">{total}</font>/{required}"), ui, text);
        }
    }

    pub fn locked_refs(&self) -> &AHashSet<i32> {
        &self.locked
    }

    fn update_locks(&mut self) {
        self.locked.clear();
        if self.sub_view {
            self.locked.extend(self.model.own_item_refs());
        }
    }

    pub fn slot_bitmaps(&self) -> impl Iterator<Item = (&str, &[Quad])> {
        let furni = self.slots.iter().filter_map(|(name, key)| self.icons.get(key).map(|q| (name.as_str(), q.as_slice())));
        furni.chain(self.token_icons.bitmaps()).chain(self.progress.bitmaps())
    }

    pub(super) fn clear_icons(&mut self) {
        self.icons.clear();
    }

    pub(super) fn add_slots(&mut self, slots: &[(String, (i32, bool, GuildData))]) {
        self.slots.extend(slots.iter().cloned());
    }

    pub(super) fn show_parties(&mut self, own: &model::Party, other: &model::Party) {
        self.slots = furni_slots(own, other);
        let slots = &self.slots;
        self.icons.retain(|k, _| slots.iter().any(|(_, s)| s == k));
        self.locked.clear();
        self.locked.extend(own.groups.iter().flat_map(|g| g.items.iter().map(|i| i.ref_id)));
    }
}

fn furni_slots(own: &model::Party, other: &model::Party) -> Vec<(String, (i32, bool, GuildData))> {
    let cells = |side: Side, party: &model::Party| {
        let slots = party.cells().enumerate().filter_map(|(index, offered)| {
            let Offered::Furni(group) = offered else { return None };
            let guild = group.items.first().map_or_else(GuildData::default, |item| GuildData::from_values(&item.data.values));
            Some((side.slot(index), (group.type_id, group.wall, guild)))
        });
        slots.collect::<Vec<_>>()
    };
    let mut slots = cells(Side::Own, own);
    slots.extend(cells(Side::Other, other));
    slots
}

fn enabled(ctx: &Ctx, key: &str) -> bool {
    super::variable(ctx, key).is_some_and(|v| matches!(v.to_lowercase().as_str(), "1" | "true"))
}

fn notice(ctx: &mut Ctx, key: &str) {
    let text = ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(key)).unwrap_or_else(|| key.to_string());
    let icon = NotificationIcon::Asset(STAMP_ICON.into());
    ctx.emit(Event::Notify(Notification::new(text, NotificationStyle::Info).icon(icon)));
}

fn alert(kind: AlertKind, title: &str, summary: String) -> Event {
    Event::Alert(Alert { kind, title: title.into(), summary })
}

impl super::Inventory {
    pub(super) fn send_trade_request(ctx: &mut Ctx, request: Request) {
        match request {
            Request::AddItem(id) => ctx.post(&AddItemToTrade(id)),
            Request::AddItems(ids) => ctx.post(&AddItemsToTrade(ids)),
            Request::RemoveItem(id) => ctx.post(&RemoveItemFromTrade(id)),
            Request::AddTokens(assets) => ctx.post(&AddNftToTrade(assets)),
            Request::RemoveToken(asset) => ctx.post(&RemoveNftFromTrade(asset)),
            Request::Silver { raise } => ctx.post(&SilverFee(raise)),
            Request::Accept => ctx.post(&AcceptTrading),
            Request::Unaccept => ctx.post(&UnacceptTrading),
            Request::ConfirmAccept => ctx.post(&ConfirmAcceptTrading),
            Request::ConfirmDecline => ctx.post(&ConfirmDeclineTrading),
            Request::Close => ctx.post(&CloseTrading),
        }
    }

    fn trade_alert(ctx: &mut Ctx, alert_kind: TradeAlert) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let texts = Texts(|k: &str| boot.gamedata.texts.get(k));
        let event = match alert_kind {
            TradeAlert::Scam => alert(AlertKind::Alert, TITLE, "${inventory.trading.warning.other_not_offering}".into()),
            TradeAlert::OtherCancelled => alert(AlertKind::Alert, TITLE, "${inventory.trading.info.closed}".into()),
            TradeAlert::AlreadyOpen => alert(AlertKind::Alert, TITLE, "${inventory.trading.info.already_open}".into()),
            TradeAlert::TooManyItems => {
                alert(AlertKind::Alert, "${trading.items.too_many_items.title}", "${trading.items.too_many_items.desc}".into())
            }
            TradeAlert::OpenFailed { reason, other_user_name } => {
                let key = format!("inventory.trading.openfail.{reason}");
                let text = texts.with(&key, "otherusername", &other_user_name);
                let subtitle = texts.get("${inventory.trading.openfail.caption}");
                alert(AlertKind::Simple { subtitle }, "${inventory.trading.openfail.title}", text)
            }
            TradeAlert::CommitError => {
                let subtitle = texts.get("${inventory.trading.notification.commiterror.caption}");
                alert(AlertKind::Simple { subtitle }, TITLE, "${inventory.trading.notification.commiterror.info}".into())
            }
        };
        ctx.emit(event);
    }

    pub(super) fn apply_trade_outputs(&mut self, ctx: &mut Ctx) {
        for output in self.trading.model.drain() {
            match output {
                Output::Send(request) => Self::send_trade_request(ctx, request),
                Output::Alert(a) => Self::trade_alert(ctx, a),
                Output::OwnNotification(text) => self.trade_notify(ctx, Side::Own, text),
                Output::OtherNotification(text) => self.trade_notify(ctx, Side::Other, text),
                Output::Notice(key) => notice(ctx, key),
                Output::SubViewClosed => {
                    self.trading.scam.close();
                    self.toggle_trade_sub_view(ctx, false);
                }
            }
        }
        self.refresh_trade(ctx);
    }

    fn trade_notify(&mut self, ctx: &Ctx, side: Side, text: &str) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let caption = ui::layout::localize(text, |k| boot.gamedata.texts.get(k));
        if let Some(full) = self.trading.full.as_mut() {
            view::notify(full, side, caption);
        }
    }

    pub(super) fn ensure_trade_thumbs(&mut self, ctx: &mut Ctx) {
        if self.trading.thumbs.is_none() {
            let coins = ctx.state.instantiate("inventory_thumb_credits").map(CoinThumb::new);
            self.trading.thumbs = coins.zip(ctx.state.instantiate("inventory_thumb_nft").map(TokenThumb::new));
        }
    }

    pub(super) fn fill_trade_cells(&mut self, ctx: &Ctx, node: &mut Node, own: &model::Party, other: &model::Party) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let catalogue = Catalogue { ui: &boot.content.ui, chat: &boot.content.chat, gamedata: &boot.gamedata };
        let (Some((coins, tokens)), Some(inventory)) = (self.trading.thumbs.as_ref(), self.view.as_ref()) else { return };
        self.trading.token_icons.clear();
        let mut cells = Cells { inventory, coins, tokens, icons: &mut self.trading.token_icons, catalogue: &catalogue };
        view::update_grid(node, &mut cells, Side::Own, own);
        view::update_grid(node, &mut cells, Side::Other, other);
    }

    fn ensure_trade_view(&mut self, ctx: &mut Ctx) {
        self.ensure_trade_thumbs(ctx);
        if self.trading.full.is_some() {
            return;
        }
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let [full, minimized, _] = &boot.content.ui.inventory_trading;
        let mut full = full.root.clone();
        view::setup(&mut full);
        for name in ["info_border_highlighted", "info_text_highlighted"] {
            if let Some(n) = full.find_mut(name) {
                n.visible = false;
            }
        }
        self.trading.full = Some(full);
        self.trading.minimized = Some(minimized.root.clone());
    }

    pub(super) fn toggle_trade_sub_view(&mut self, ctx: &mut Ctx, trading: bool) {
        self.ensure_view(ctx);
        self.ensure_trade_view(ctx);
        if !self.visible {
            self.visible = true;
            self.request_missing(ctx);
        }
        if trading && self.current() != super::view::Category::Furni {
            self.show_category(ctx, super::view::Category::Furni);
        }
        if trading && matches!(ctx.state.placing, Some(crate::host::Placement::Inventory { .. })) {
            ctx.state.placing = None;
        }
        if self.trading.sub_view == trading {
            return;
        }
        self.trading.sub_view = trading;
        self.hide_tokens_from_furni(ctx, trading);
        if trading {
            self.tokens.trade_started();
        }
        self.trading.update_locks();
        self.trading.shown_minimized = self.trading.model.minimized;
        let node = if trading { self.trade_sub_node() } else { None };
        if let Some(view) = self.view.as_mut() {
            frame::set_sub_view(&mut view.window, node);
        }
        self.rebuild_thumbs();
    }

    fn trade_sub_node(&self) -> Option<Node> {
        if self.trading.model.minimized { self.trading.minimized.clone() } else { self.trading.full.clone() }
    }

    pub(super) fn refresh_trade(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let texts = Texts(|k: &str| boot.gamedata.texts.get(k));
        let warning = enabled(ctx, WARNING_ENABLED);
        let silver = ctx.state.wallet.points(SILVER);
        let Some(mut full) = self.trading.full.take() else { return };
        let model = std::mem::take(&mut self.trading.model);
        self.fill_trade_cells(ctx, &mut full, &model.own, &model.other);
        view::update_user_interface(&mut full, &model, &texts, warning, silver);
        self.trading.show_progress(&mut full, &model, &boot.content.ui, &mut ctx.state.text);
        view::stack(&mut full);
        self.trading.model = model;
        self.trading.full = Some(full);
        self.trading.slots = furni_slots(&self.trading.model.own, &self.trading.model.other);
        let slots = &self.trading.slots;
        self.trading.icons.retain(|k, _| slots.iter().any(|(_, s)| s == k));
        self.trading.update_locks();
        if self.trading.sub_view
            && let Some(node) = self.trade_sub_node()
            && let Some(view) = self.view.as_mut()
        {
            frame::replace_sub_view(&mut view.window, node);
        }
        self.rebuild_thumbs();
    }

    pub(super) fn trade_close_check(&mut self, ctx: &mut Ctx) {
        let hidden = self.trading.was_visible && !self.visible;
        self.trading.was_visible = self.visible;
        if hidden && self.wired.model.running() {
            self.wired.model.inventory_closing();
            self.apply_wired_outputs(ctx);
        }
        if hidden && self.trading.model.running() {
            if let Err(e) = self.trading.model.inventory_closing() {
                log::warn!("trading: {e:?}");
            }
            self.apply_trade_outputs(ctx);
        }
    }

    pub(super) fn tick_trading(&mut self, ctx: &mut Ctx, dt: f32) {
        match self.trading.model.tick(dt) {
            Ok(false) => {}
            Ok(true) => self.apply_trade_outputs(ctx),
            Err(e) => log::warn!("trading: {e:?}"),
        }
    }

    pub(super) fn sync_trading(&mut self, ctx: &mut Ctx) {
        let running = self.trading.model.running() || self.wired.model.running();
        let minimized = !matches!(self.current(), super::view::Category::Furni | super::view::Category::Collectibles);
        self.trading.model.minimized = minimized;
        let Some(view) = self.view.as_mut() else { return };
        if running != self.trading.tabs_disabled {
            self.trading.tabs_disabled = running;
            frame::disable_non_trading_tabs(&mut view.window, running);
            let trading = self.trading.model.running();
            self.show_tokens_tab(ctx, trading);
            if !trading {
                self.tokens.lock(std::iter::empty());
            }
        }
        if self.trading.sub_view && minimized != self.trading.shown_minimized {
            self.trading.shown_minimized = minimized;
            if let Some(node) = self.trade_sub_node() {
                frame::replace_sub_view(&mut self.view.as_mut().expect("view exists").window, node);
            }
        }
        self.sync_trade_buttons(ctx);
        self.draw_trade_icons(ctx);
        self.trading.token_icons.draw(ctx.state);
    }

    fn draw_trade_icons(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let gamedata = &boot.gamedata;
        for &(_, (type_id, wall, ref guild)) in &self.trading.slots {
            let kind = if wall { gamedata.furnidata.wall(type_id) } else { gamedata.furnidata.floor(type_id) };
            let key = (type_id, wall, guild.clone());
            if self.trading.icons.contains_key(&key) {
                let loaded = kind.is_some_and(|kind| ctx.state.assets.pin(assets::gamedata::base_class(&kind.classname)));
                if loaded {
                    continue;
                }
                self.trading.icons.remove(&key);
            }
            let Some(kind) = kind else { continue };
            crate::imaging::group_badge::ensure(ctx, &guild.badge);
            let mut quads = Vec::new();
            let color = assets::gamedata::color_index(&kind.classname);
            self.images.icon_with(
                &mut ctx.state.assets,
                gamedata,
                &kind.classname,
                color,
                Some(guild),
                super::ICON_CENTER,
                &mut quads,
            );
            if !quads.is_empty() {
                self.trading.icons.insert(key, quads);
            }
        }
    }

    pub(super) fn tab_disabled(&self, name: &str) -> bool {
        self.view.as_ref().is_some_and(|v| frame::tab_disabled(&v.window, name))
    }
}
