use ahash::AHashMap;
use assets::gamedata::Variables;
use proto::messages::{
    BuyPrivateMarketplaceOffer, CancelAllPrivateMarketplaceOffers, CancelPrivateMarketplaceOffer, Friend,
    GetReceivedPrivateMarketplaceOffers, GetSentPrivateMarketplaceOffers, PrivateOffer,
};
use ui::layout::Node;
use ui::skin::State;
use ui::window::Window;

use super::offer::MarketOffer;
use super::pages::Direction;
use super::{Env, FAILED_TOPIC, OPEN, SOLD, emit_confirm, not_enough_credits, row};
use crate::engine::text::TextCache;
use crate::search::fuzzy::{Query, keep_best};
use crate::host::{AlertKind, ConfirmAction, Ctx};
use crate::content::layouts::MarketplaceLayouts;
use crate::modules::game_catalog::product::alert;

const HOLDER: &str = "marketPlacePrivateWidget";
const LIST: &str = "offers";
const SORT_MENU: &str = "price_sort";
const SEARCH_INPUT: &str = "search_input";
pub const ROW_PREFIX: &str = "market_private_";
pub const IMAGE_PREFIX: &str = "market_private_image_";
const TIMEOUT: f64 = 15.0;
const BUY_WIDTH: i32 = 75;
const DESC_Y: i32 = 19;
const USAGE_Y: i32 = 42;
const USAGE_GAP: i32 = 12;
const STATUS_HEIGHTS: (i32, i32) = (50, 20);
const TOOLBAR_GAP: i32 = 6;
const FITTED: [&str; 5] = ["item_name", "item_desc", "item_price", "item_usage_state", "offer_count"];
const ITEMLIST: &str = "_ITEMLIST";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Key {
    Offer(i32),
    All,
}

struct Pending {
    key: Key,
    direction: Direction,
    deadline: f64,
}

pub enum Action {
    None,
    Menu(&'static str),
    Field,
}

pub struct Render<'a> {
    pub env: Env<'a>,
    pub friends: &'a AHashMap<i32, Friend>,
    pub text: &'a mut TextCache,
}

pub struct PrivateWidget {
    direction: Direction,
    offers: Option<Vec<PrivateOffer>>,
    query: String,
    failed: bool,
    deadline: Option<f64>,
    pending: Vec<Pending>,
    template: Node,
}

fn list_mut(window: &mut Window) -> Option<&mut Node> {
    let list = window.node_mut(LIST)?;
    if list.find_tag(ITEMLIST).is_some() { list.find_tag_mut(ITEMLIST) } else { Some(list) }
}

fn row_id(path: &[String]) -> Option<i32> {
    path.iter().find_map(|p| p.strip_prefix(ROW_PREFIX)?.parse().ok())
}

fn alert_text(ctx: &mut Ctx, key: &str, fallback: &str) {
    let texts = ctx.state.boot.as_ref().map(|b| &b.gamedata.texts);
    let (title, summary) = match texts {
        Some(t) => (row::text_or(t, "catalog.marketplace.operation_failed.topic", "Marketplace"), row::text_or(t, key, fallback)),
        None => (FAILED_TOPIC.to_string(), fallback.to_string()),
    };
    ctx.emit(alert(AlertKind::Alert, title, summary));
}

pub fn render_ctx<'a>(ctx: &'a mut Ctx) -> Option<Render<'a>> {
    let state = &mut *ctx.state;
    let boot = state.boot.as_ref()?;
    Some(Render {
        env: Env { gamedata: &boot.gamedata, ui: &boot.content.ui, safety_locked: state.me.as_ref().is_some_and(|m| m.account_safety_locked) },
        friends: &state.friends,
        text: &mut state.text,
    })
}

impl PrivateWidget {
    pub fn open(window: &mut Window, layouts: &MarketplaceLayouts, texts: &Variables, direction: Direction) -> Option<Self> {
        let holder = window.node_mut(HOLDER)?;
        let (w, h) = (holder.rect.w, holder.rect.h);
        let mut panel = layouts.private_offers.root.clone();
        panel.rect.x = 0;
        panel.rect.y = 0;
        panel.resize(w, h);
        if let Some(n) = panel.find_mut("refresh") {
            n.set_caption(&row::text_or(texts, "generic.refresh", "Refresh"));
        }
        if let Some(n) = panel.find_mut("recall_all_button") {
            n.set_caption(&row::text_or(texts, "shop.marketplace.recall.all.button", "Recall all"));
        }
        if let Some(n) = panel.find_mut("search_button") {
            n.set_caption(&row::text_or(texts, "generic.search", "Search"));
        }
        if let Some(menu) = panel.find_mut(SORT_MENU) {
            ui::dropmenu::populate(
                menu,
                vec![
                    row::text_or(texts, "shop.marketplace.sort.label", "Sort by:"),
                    row::text_or(texts, "shop.marketplace.highest.price", "Most expensive"),
                    row::text_or(texts, "shop.marketplace.lowest.price", "Least expensive"),
                ],
            );
            ui::dropmenu::select(menu, 0);
        }
        holder.children = vec![panel];
        window.arrange();
        Some(Self {
            direction,
            offers: None,
            query: String::new(),
            failed: false,
            deadline: None,
            pending: Vec::new(),
            template: layouts.offer_row.root.clone(),
        })
    }

    pub fn request(&mut self, ctx: &mut Ctx, window: &mut Window) {
        self.offers = None;
        match self.direction {
            Direction::Received => ctx.post(&GetReceivedPrivateMarketplaceOffers),
            Direction::Sent => ctx.post(&GetSentPrivateMarketplaceOffers),
        }
        self.failed = false;
        self.deadline = Some(ctx.time() + TIMEOUT);
        if let Some(mut r) = render_ctx(ctx) {
            self.render(window, &mut r);
        }
    }

    pub fn set_offers(&mut self, window: &mut Window, r: &mut Render, direction: Direction, offers: Vec<PrivateOffer>) {
        if self.direction != direction {
            return;
        }
        self.deadline = None;
        self.failed = false;
        self.offers = Some(offers);
        self.render(window, r);
    }

    fn sent(&self) -> bool {
        self.direction == Direction::Sent
    }

    fn is_pending(&self, key: Key) -> bool {
        self.pending.iter().any(|p| p.key == key)
    }

    fn clear_pending(&mut self, key: Key) {
        self.pending.retain(|p| p.key != key);
    }

    fn can_recall_all(&self) -> bool {
        self.sent()
            && self.offers.as_ref().is_some_and(|o| o.iter().any(|o| o.status == OPEN))
            && !self.pending.iter().any(|p| p.direction == Direction::Sent)
    }

    fn name(&self, env: &Env, offer: &MarketOffer) -> String {
        let name = offer.name(env.gamedata);
        if !name.is_empty() {
            return name;
        }
        row::text_with(&env.gamedata.texts, "catalog.marketplace.private.unknown_furni", "Furniture #%id%", "id", &offer.furni_id.to_string())
    }

    fn other(&self, r: &Render, offer: &PrivateOffer) -> String {
        let id = if self.sent() { offer.target_id } else { offer.owner_id };
        r.friends.get(&id).map(|f| f.name.clone()).unwrap_or_else(|| {
            row::text_with(&r.env.gamedata.texts, "catalog.marketplace.private.unknown_habbo", "Habbo #%id%", "id", &id.to_string())
        })
    }

    pub fn render(&mut self, window: &mut Window, r: &mut Render) {
        let texts = &r.env.gamedata.texts;
        let sent = self.sent();
        let mut offers: Vec<&PrivateOffer> = self.offers.iter().flatten().collect();
        let sort = window.root.find(SORT_MENU).and_then(ui::dropmenu::selection).unwrap_or(0);
        if !sent && sort > 0 {
            let cheapest = sort == 2;
            offers.sort_by_key(|o| if cheapest { o.price } else { -o.price });
        }
        let label = if sent {
            row::text_or(texts, "shop.marketplace.offered_to.label", "Offered to:")
        } else {
            row::text_or(texts, "shop.marketplace.offered_by.label", "Offered by:")
        };
        let mut query = Query::new(&self.query);
        let mut found = Vec::new();
        for offer in offers {
            let data = MarketOffer::from(offer);
            let name = self.name(&r.env, &data);
            let other = self.other(r, offer);
            if let Some(rank) = query.find_in([&*name, &*other], [&*data.description(r.env.gamedata)]) {
                found.push((rank, self.row(r, &data, offer, &name, &format!("{label} {other}"))));
            }
        }
        keep_best(&mut found);
        let rows: Vec<Node> = found.into_iter().map(|(_, row)| row).collect();
        let count = rows.len();
        let right = window.root.find(LIST).map_or(0, |l| l.rect.x + self.template.rect.w.min(l.rect.w));
        if let Some(list) = list_mut(window) {
            list.children = rows;
        }
        window.show(LIST, count > 0);
        self.toolbar(window, texts, count, right);
        self.fit_rows(window, r);
        window.arrange();
    }

    fn row(&self, r: &Render, data: &MarketOffer, offer: &PrivateOffer, name: &str, desc: &str) -> Node {
        let texts = &r.env.gamedata.texts;
        let sent = self.sent();
        let mut row = self.template.clone();
        row.name = format!("{ROW_PREFIX}{}", offer.offer_id).into();
        row::set(&mut row, "item_name", name);
        row::set(&mut row, "item_desc", desc);
        row::set(
            &mut row,
            "item_price",
            row::text_with(texts, "catalog.marketplace.offer.price_own_item", "Price: %price% Credits", "price", &offer.price.to_string()),
        );
        row::show(&mut row, "more_button", false);
        let open = offer.status == OPEN;
        let count_y = row.find("offer_count").map_or(0, |n| n.rect.y);
        if let Some(n) = row.find_mut("offer_count") {
            n.visible = open;
            if open {
                n.caption = row::time_left(texts, offer.time_left_minutes);
            }
        }
        if let Some(n) = row.find_mut("item_desc") {
            n.visible = true;
            n.rect.y = DESC_Y;
        }
        row::usage(&mut row, data, texts);
        if let Some(n) = row.find_mut("item_usage_state") {
            n.rect.y = if open { count_y + USAGE_GAP } else { USAGE_Y };
        }
        if data.item.usage().is_some()
            && let Some(bottom) = row.find("item_usage_state").map(|n| n.rect.y + n.rect.h)
        {
            let width = row.rect.w;
            row.resize(width, row.rect.h.max(bottom + 1));
        }
        row::overlays(&mut row, data);
        for name in ["unique_item_overlay_widget", "rarity_item_overlay_widget"] {
            row::show(&mut row, name, false);
        }
        row::image_slot(&mut row, &format!("{IMAGE_PREFIX}{}", offer.offer_id));
        let disabled = self.is_pending(Key::Offer(offer.offer_id)) || (sent && self.is_pending(Key::All));
        if let Some(b) = row.find_mut("buy_button") {
            let h = b.rect.h;
            b.width_limits = (BUY_WIDTH, BUY_WIDTH);
            b.resize(BUY_WIDTH, h);
            let caption = if !open && offer.status == SOLD {
                row::text_or(texts, "shop.marketplace.own.offers.category.sold", "Sold")
            } else if !open {
                row::text_or(texts, "shop.marketplace.own.offers.category.expired", "Expired")
            } else if sent {
                row::text_or(texts, "catalog.marketplace.offer.pick", "Take back")
            } else {
                row::text_or(texts, "buy", "Buy")
            };
            b.set_caption(&caption);
            b.state = if !open || disabled { State::Disabled } else { State::Default };
        }
        row
    }

    fn toolbar(&self, window: &mut Window, texts: &Variables, count: usize, right: i32) {
        let rect = |w: &Window, n: &str| w.root.find(n).map(|n| n.rect);
        if let (Some(refresh), Some(search), Some(_)) = (rect(window, "refresh"), rect(window, "search_button"), rect(window, "search_border")) {
            let refresh_x = right - refresh.w;
            let search_x = refresh_x - search.w - TOOLBAR_GAP;
            if let Some(n) = window.node_mut("refresh") {
                n.rect.x = refresh_x;
            }
            if let Some(n) = window.node_mut("search_button") {
                n.rect.x = search_x;
            }
            if let Some(n) = window.node_mut("search_border") {
                let h = n.rect.h;
                n.resize(search_x - TOOLBAR_GAP, h);
            }
        }
        let sent = self.sent();
        let recall_visible = sent && !self.failed;
        if let Some(n) = window.node_mut("recall_all_button") {
            n.rect.x = right - n.rect.w;
            n.visible = recall_visible;
            n.state = if self.can_recall_all() { State::Default } else { State::Disabled };
        }
        let sort_visible = !sent && !self.failed;
        if let Some(n) = window.node_mut(SORT_MENU) {
            n.rect.x = right - n.rect.w;
            n.visible = sort_visible;
        }
        let anchor = if sent { ("recall_all_button", recall_visible) } else { (SORT_MENU, sort_visible) };
        let anchor_x = rect(window, anchor.0).filter(|_| anchor.1).map(|r| r.x - TOOLBAR_GAP);
        let status = if self.failed {
            row::text_or(texts, "catalog.marketplace.private.load_failed", "Could not load offers. Try Refresh.")
        } else if self.offers.is_none() {
            row::text_or(texts, "generic.loading", "Loading\u{2026}")
        } else if count > 0 {
            row::text_with(texts, "catalog.marketplace.items_found", "Found %count% items", "count", &count.to_string())
        } else {
            row::text_or(texts, "catalog.marketplace.no_items", "No items found")
        };
        let failed = self.failed;
        if let Some(n) = window.node_mut("status") {
            n.rect.w = anchor_x.unwrap_or(right) - n.rect.x;
            let flag = if failed { "true" } else { "false" };
            n.vars.insert("multiline".into(), flag.into());
            n.vars.insert("word_wrap".into(), flag.into());
            n.rect.h = if failed { STATUS_HEIGHTS.0 } else { STATUS_HEIGHTS.1 };
            n.caption = status;
        }
    }

    fn fit_rows(&self, window: &mut Window, r: &mut Render) {
        let width = self.template.rect.w.min(window.root.find(LIST).map_or(self.template.rect.w, |l| l.rect.w));
        let Some(list) = list_mut(window) else { return };
        for row in &mut list.children {
            let h = row.rect.h;
            row.resize(width, h);
            let left = row.find("image_container").map_or(0, |n| n.rect.x);
            let Some(button) = row.find_mut("buy_button") else { continue };
            button.rect.x = width - button.rect.w - left;
            button.rect.y = (h - button.rect.h) / 2;
            let button_x = button.rect.x;
            for name in FITTED {
                let Some(n) = row.find_mut(name) else { continue };
                n.vars.insert("auto_size".into(), "none".into());
                n.rect.w = (button_x - n.rect.x - left).max(0);
                n.width_limits = (n.rect.w, n.rect.w);
                let measure = |s: &str| {
                    let probe = Node { caption: s.to_string(), ..n.clone() };
                    crate::windows::text_width(r.env.ui, r.text, &probe) as f32
                };
                if let Some(fitted) = row::ellipsize(&n.caption, n.rect.w as f32, measure) {
                    n.caption = fitted;
                }
            }
        }
    }

    pub fn click(&self, window: &Window, path: &[String]) -> Action {
        let has = |name: &str| path.iter().any(|p| p == name);
        if row_id(path).is_some() {
            return Action::None;
        }
        if has(SORT_MENU) && window.root.find(SORT_MENU).is_some_and(|n| n.visible) {
            return Action::Menu(SORT_MENU);
        }
        if has(SEARCH_INPUT) {
            return Action::Field;
        }
        Action::None
    }

    pub fn tick(&mut self, ctx: &mut Ctx, window: &mut Window) -> bool {
        let now = ctx.time();
        let mut changed = false;
        if self.deadline.is_some_and(|d| now >= d) {
            self.deadline = None;
            self.failed = true;
            changed = true;
        }
        let expired: Vec<(Key, Direction)> = self.pending.iter().filter(|p| now >= p.deadline).map(|p| (p.key, p.direction)).collect();
        for (key, direction) in expired {
            self.clear_pending(key);
            if self.direction == direction {
                self.request(ctx, window);
            }
            changed = true;
        }
        if changed && let Some(mut r) = render_ctx(ctx) {
            self.render(window, &mut r);
        }
        changed
    }

    pub fn clicked(&mut self, ctx: &mut Ctx, window: &mut Window, path: &[String]) -> Option<MarketOffer> {
        let has = |name: &str| path.iter().any(|p| p == name);
        if has("refresh") {
            self.request(ctx, window);
            return None;
        }
        if has("search_button") {
            self.apply_search(ctx, window);
            return None;
        }
        if has("clear_search") {
            window.caption(SEARCH_INPUT, "");
            self.apply_search(ctx, window);
            return None;
        }
        if has("recall_all_button") {
            self.recall(ctx, window, None);
            return None;
        }
        let id = row_id(path).filter(|_| has("buy_button"))?;
        let enabled = window.root.find(&format!("{ROW_PREFIX}{id}")).and_then(|r| r.find("buy_button")).is_some_and(|b| b.state != State::Disabled);
        let offer = self.offers.as_ref().and_then(|o| o.iter().find(|o| o.offer_id == id)).filter(|o| o.status == OPEN)?;
        if !enabled {
            return None;
        }
        if self.sent() {
            self.recall(ctx, window, Some(id));
            return None;
        }
        if self.is_pending(Key::Offer(id)) {
            return None;
        }
        if ctx.state.me.as_ref().is_some_and(|m| m.account_safety_locked) {
            alert_text(ctx, "shop.marketplace.safety.lock", "Unlock your account to buy this offer.");
            return None;
        }
        if ctx.state.wallet.credits < offer.price {
            not_enough_credits(ctx);
            return None;
        }
        Some(MarketOffer::from(offer))
    }

    pub fn apply_search(&mut self, ctx: &mut Ctx, window: &mut Window) {
        let text = window.root.find(SEARCH_INPUT).map(|n| n.caption.clone()).unwrap_or_default();
        self.query = text.trim().to_string();
        window.show("clear_search", !text.is_empty());
        if let Some(mut r) = render_ctx(ctx) {
            self.render(window, &mut r);
        }
    }

    pub fn search_changed(&mut self, ctx: &mut Ctx, window: &mut Window) {
        let typed = window.root.find(SEARCH_INPUT).is_some_and(|n| !n.caption.is_empty());
        window.show("clear_search", typed);
        if !typed && !self.query.is_empty() {
            self.apply_search(ctx, window);
        }
    }

    pub fn menu_selected(&mut self, ctx: &mut Ctx, window: &mut Window) {
        if let Some(mut r) = render_ctx(ctx) {
            self.render(window, &mut r);
        }
    }

    fn recall(&mut self, ctx: &mut Ctx, window: &Window, target: Option<i32>) {
        let key = target.map_or(Key::All, Key::Offer);
        let button_enabled = match target {
            Some(id) => window.root.find(&format!("{ROW_PREFIX}{id}")).and_then(|r| r.find("buy_button")),
            None => window.root.find("recall_all_button"),
        }
        .is_some_and(|b| b.state != State::Disabled);
        if self.is_pending(key) || self.is_pending(Key::All) || !button_enabled {
            return;
        }
        let Some(texts) = ctx.state.boot.as_ref().map(|b| &b.gamedata.texts) else { return };
        let title = row::text_or(texts, "shop.marketplace.my.private.offers", "My private offers");
        let summary = match target {
            None => row::text_or(
                texts,
                "shop.marketplace.recall.all.items",
                "Take back all your open private offers, including offers outside this search?",
            ),
            Some(_) => row::text_or(texts, "shop.marketplace.recall.item", "Are you sure you want to recall this item from the marketplace?"),
        };
        emit_confirm(ctx, title, summary, ConfirmAction::PrivateMarketplaceRecall(target));
    }

    pub fn recall_confirmed(&mut self, ctx: &mut Ctx, window: &mut Window, target: Option<i32>) {
        let key = target.map_or(Key::All, Key::Offer);
        let still_enabled = match target {
            Some(id) => window.root.find(&format!("{ROW_PREFIX}{id}")).and_then(|r| r.find("buy_button")),
            None => window.root.find("recall_all_button"),
        }
        .is_some_and(|b| b.state != State::Disabled);
        if !still_enabled || !self.sent() || self.is_pending(Key::All) || self.is_pending(key) {
            return;
        }
        match target {
            Some(id) => ctx.post(&CancelPrivateMarketplaceOffer(id)),
            None => ctx.post(&CancelAllPrivateMarketplaceOffers),
        }
        self.start_pending(ctx, window, key, Direction::Sent);
    }

    pub fn buy_confirmed(&mut self, ctx: &mut Ctx, window: &mut Window, offer_id: i32) {
        let key = Key::Offer(offer_id);
        let exists = window.root.find(&format!("{ROW_PREFIX}{offer_id}")).is_some();
        if !exists || self.direction != Direction::Received || self.is_pending(key) {
            return;
        }
        ctx.post(&BuyPrivateMarketplaceOffer(offer_id));
        self.start_pending(ctx, window, key, Direction::Received);
    }

    fn start_pending(&mut self, ctx: &mut Ctx, window: &mut Window, key: Key, direction: Direction) {
        self.pending.push(Pending { key, direction, deadline: ctx.time() + TIMEOUT });
        if let Key::Offer(id) = key
            && let Some(b) = window.node_mut(&format!("{ROW_PREFIX}{id}")).and_then(|r| r.find_mut("buy_button"))
        {
            b.state = State::Disabled;
        }
        match key {
            Key::All => {
                if let Some(mut r) = render_ctx(ctx) {
                    self.render(window, &mut r);
                }
            }
            Key::Offer(_) if direction == Direction::Sent => window.enable("recall_all_button", false),
            Key::Offer(_) => {}
        }
    }

    pub fn on_buy_result(&mut self, ctx: &mut Ctx, window: &mut Window, result: i32, offer_id: i32) {
        self.clear_pending(Key::Offer(offer_id));
        if result == 4 {
            not_enough_credits(ctx);
        } else if result != 1 {
            alert_text(ctx, "catalog.alert.purchaseerror.description", "There was a problem processing your purchase. Please retry.");
        }
        if self.direction == Direction::Received {
            self.request(ctx, window);
        }
    }

    pub fn on_cancel_result(&mut self, ctx: &mut Ctx, window: &mut Window, success: bool, ids: &[i32]) {
        self.clear_pending(Key::All);
        for id in ids {
            self.clear_pending(Key::Offer(*id));
        }
        if !success {
            alert_text(ctx, "catalog.marketplace.cancel_failed", "This private offer could not be cancelled.");
        }
        if self.sent() {
            self.request(ctx, window);
        }
    }

    pub fn image_slots(&self) -> impl Iterator<Item = (String, MarketOffer)> + '_ {
        self.offers.iter().flatten().map(|o| (format!("{IMAGE_PREFIX}{}", o.offer_id), MarketOffer::from(o)))
    }
}
