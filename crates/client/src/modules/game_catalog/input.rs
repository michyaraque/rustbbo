use assets::gamedata::color_index;

use ui::skin::State;

use super::amount::TrophyStep;
use super::confirm::{self, Answer, Confirmation, Purchase};
use super::{gift, gifting};
use super::price::Price;
use super::product::alert;
use super::product::{furni_of, product_name};
use super::view::{Click, classify};
use super::{Catalog, NAME, SEARCH_FIELD, VOUCHER_FIELD};
use crate::session::activity_points::CurrencyIcons;

const GIFT_BUTTON: &str = "catalog.purchase_confirmation.gift";
const GIFT_TITLE: &str = "catalog.purchase_confirmation.gift.title";
use crate::host::{AlertKind, Ctx, Focus};

const LAYOUT_CONTAINER: &str = "layoutContainer";

impl Catalog {
    pub(super) fn buy(&mut self, ctx: &mut Ctx, gift: bool) {
        let (Some(page), Some(index), Some(boot)) = (self.page.as_ref(), self.selected, ctx.state.boot.clone()) else { return };
        let Some(offer) = page.offers.get(index) else { return };
        if let Some(problem) = self.room_ads.missing(offer.id) {
            ctx.emit(alert(AlertKind::Alert, "${roomad.error.title}", problem));
            return;
        }
        let furni = furni_of(&boot.gamedata, offer);
        let name = product_name(furni, offer);
        let class = furni.map(|f| f.classname.to_string()).unwrap_or_default();
        let purchase = Purchase {
            page_id: page.page_id,
            offer_id: offer.id,
            extra: self.extra.clone(),
            quantity: self.quantity(),
            color: color_index(&class),
            class,
        };
        let screen = ctx.state.screen.size();
        let bonus = (self.discount() > 0).then(|| self.bonus_text(ctx));
        let mut confirmation = Confirmation::new(
            &boot.content.ui.catalog,
            purchase,
            &name,
            Price::of(offer),
            bonus.as_deref(),
            &CurrencyIcons::new(boot.gamedata.clone()),
            screen,
        );
        if gift {
            let texts = &boot.gamedata.texts;
            let local = |key: &str| texts.get(key).unwrap_or_default();
            confirmation.turn_into_gifting(&local(GIFT_BUTTON), &local(GIFT_TITLE));
        }
        self.confirmation = Some(confirmation);
    }
    pub(super) fn answer(&mut self, ctx: &mut Ctx, answer: Answer) {
        let Some(confirmation) = self.confirmation.as_mut() else { return };
        match answer {
            Answer::Cancel => self.confirmation = None,
            Answer::Buy if confirmation.gift => self.open_gift(ctx),
            Answer::Buy if !confirmation.pending => {
                confirmation.send();
                let p = confirmation.purchase.clone();
                if let Some(order) = self.room_ads.order(p.page_id, p.offer_id, ctx.time() * 1000.0) {
                    ctx.post(&order);
                    return;
                }
                ctx.send("PurchaseFromCatalog", |w| {
                    w.int(p.page_id).int(p.offer_id).str(&p.extra).int(p.quantity);
                });
            }
            Answer::Buy => {}
        }
    }
    pub(super) fn press(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if self.gift.as_ref().is_some_and(|g| g.window.accepts(&ctx.state.ui, x, y)) {
            return;
        }
        if let Some(c) = self.confirmation.as_ref()
            && c.window.accepts(&ctx.state.ui, x, y)
        {
            if c.window.drag_handle(x, y) {
                self.drag = None;
            }
            return;
        }
        if self.market.press(ctx, x, y) {
            return;
        }
        let Some(view) = self.view.as_ref().filter(|_| self.visible) else { return };
        if !view.window.accepts(&ctx.state.ui, x, y) {
            return;
        }
        if view.window.drag_handle(x, y) {
            self.drag = Some((x - view.window.origin.0, y - view.window.origin.1));
            return;
        }
        match view.window.hit(x, y).and_then(|p| classify(&p)) {
            Some(Click::Offer(i)) => {
                self.press_offer(ctx, i);
                self.grabbed = Some(i);
            }
            Some(Click::Featured(i)) => self.follow(ctx, i),
            _ => {}
        }
    }
    pub(super) fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some(g) = self.gift.as_ref()
            && g.window.accepts(&ctx.state.ui, x, y)
        {
            if let Some(click) = g.window.hit(x, y).and_then(|p| gift::classify(&p)) {
                self.gift_click(ctx, click);
            }
            return;
        }
        if let Some(c) = self.confirmation.as_ref()
            && c.window.accepts(&ctx.state.ui, x, y)
        {
            if let Some(answer) = c.window.hit(x, y).and_then(|p| confirm::classify(&p)) {
                self.answer(ctx, answer);
            }
            return;
        }
        if let Some(view) = self.view.as_mut() {
            let handled = self.market.click_overlay(ctx, x, y, &mut view.window);
            self.dirty |= std::mem::take(&mut self.market.changed);
            if handled {
                return;
            }
        }
        let Some(view) = self.view.as_mut().filter(|_| self.visible) else { return };
        if self.room_ads.click_popup(ctx, &mut view.window, x, y) {
            self.dirty = true;
            return;
        }
        if !view.window.accepts(&ctx.state.ui, x, y) {
            return;
        }
        if view.has(super::room_ad::WIDGET)
            && let Some(path) = view.window.hit(x, y)
            && self.room_ads.click(ctx, &view.window, &path)
        {
            return;
        }
        if let Some(path) = view.window.hit(x, y).filter(|p| p.iter().any(|n| n == LAYOUT_CONTAINER))
            && self.market.click(ctx, &mut view.window, &path)
        {
            self.dirty |= std::mem::take(&mut self.market.changed);
            return;
        }
        let Some(view) = self.view.as_ref() else { return };
        match view.window.hit(x, y).and_then(|p| classify(&p)) {
            Some(Click::Close) => self.visible = false,
            Some(Click::Tab(i)) => {
                let page = self.tab_index(i).and_then(|tab| self.navigation.as_mut()?.select_tab(tab));
                self.navigate(ctx, page);
            }
            Some(Click::Row(i)) => {
                let page = self.rows.get(i).map(|r| r.path.clone()).and_then(|path| self.navigation.as_mut()?.activate(&path));
                self.navigate(ctx, page);
            }
            Some(Click::Buy) => self.buy(ctx, false),
            Some(Click::Gift) if view.window.root.find("gift_button").is_some_and(|b| b.state != State::Disabled) => {
                gifting::log_event(ctx, "click", gifting::BUY_AS_GIFT);
                self.buy(ctx, true);
            }
            Some(Click::Rotate(left)) => self.rotate(ctx, left),
            Some(Click::VoucherField) => ctx.state.focus = Some(Focus::new(NAME, VOUCHER_FIELD, self.voucher.clone())),
            Some(Click::Redeem) => {
                let code = std::mem::take(&mut self.voucher);
                self.redeem(ctx, &code);
            }
            Some(Click::Quantity) => self.focus_quantity(ctx),
            Some(Click::Inscription) => self.focus_inscription(ctx),
            Some(Click::Model(next)) => self.trophy_step(ctx, TrophyStep::Model(next)),
            Some(Click::Colour(i)) if self.recolor.is_some() => self.pick_colour(i),
            Some(Click::Colour(i)) => self.trophy_step(ctx, TrophyStep::Grade(i)),
            Some(Click::SearchField) => ctx.state.focus = Some(Focus::new(NAME, SEARCH_FIELD, self.search.query.clone())),
            Some(Click::ClearSearch) => {
                ctx.state.focus = Some(Focus::new(NAME, SEARCH_FIELD, ""));
                self.search.reset();
                self.clear_search(ctx);
            }
            Some(Click::StartGuildPurchase) => {
                ctx.post(&proto::messages::GetGuildCreationInfo);
                self.visible = false;
            }
            Some(Click::PlaceOne) => self.request_mover(ctx, false),
            Some(Click::PlaceMany) => self.request_mover(ctx, true),
            Some(Click::TryBuilder) => self.try_builder(ctx),
            Some(Click::BuilderBuy(i)) => self.builder_buy(ctx, i),
            Some(Click::Gift | Click::Offer(_) | Click::Featured(_)) | None => {}
        }
    }
    pub(super) fn hover(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        self.drag_offer_out(ctx, x, y);
        if let Some(g) = self.gift.as_mut() {
            g.window.hover(x, y, false);
            g.hover_suggestion(x, y);
        }
        if let Some(c) = self.confirmation.as_mut() {
            c.window.hover(x, y, false);
        }
        self.market.hover(x, y);
        self.room_ads.hover(x, y);
        let Some(view) = self.view.as_mut().filter(|_| self.visible) else { return };
        if let Some((dx, dy)) = self.drag {
            view.window.origin = (x - dx, y - dy);
        }
        view.window.hover(x, y, false);
        let row = view.window.accepts(&ctx.state.ui, x, y).then(|| view.window.hit(x, y)).flatten().and_then(|p| match classify(&p) {
            Some(Click::Row(i)) => Some(i),
            _ => None,
        });
        if row != self.hovered {
            self.hovered = row;
            self.refresh_tree(ctx);
        }
    }

    pub(super) fn redeem(&mut self, ctx: &mut Ctx, code: &str) {
        if code.is_empty() {
            ctx.emit(alert(AlertKind::Alert, "${catalog.voucher.empty.title}", "${catalog.voucher.empty.desc}"));
            return;
        }
        ctx.send("RedeemVoucher", |w| {
            w.str(code);
        });
    }
}
