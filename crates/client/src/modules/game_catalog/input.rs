use assets::gamedata::{Gamedata, color_index};
use proto::messages::ClubOffer;

use ui::skin::State;

use super::amount::TrophyStep;
use super::confirm::{self, Answer, Confirmation, IMAGE_SLOT, Purchase};
use super::{gift, gifting};
use super::price::Price;
use super::pictures::{Picture, Pictures, Stance};
use super::product::{WALL, alert, catalogue_url, furni_of, main_product, offer_name};
use super::product_images::product_image;
use super::shop_drag::Grabbed;
use super::view::{Click, classify};
use super::{Catalog, NAME, SEARCH_FIELD, VOUCHER_FIELD};
use super::club::Request;
use super::mode::CatalogType;
use crate::imaging::furni_image::item_class;
use crate::session::activity_points::SILVER;
use crate::session::club::open_center;
use crate::session::wallet::Shortage;
use super::search::SEARCH_PAGE;

const GIFT_BUTTON: &str = "catalog.purchase_confirmation.gift";
const GIFT_TITLE: &str = "catalog.purchase_confirmation.gift.title";
use crate::host::{AlertKind, Ctx, Event, Focus};

pub(super) const CANVAS_HOLDER: &str = "room_canvas_container";
const LAYOUT_CONTAINER: &str = "layoutContainer";

fn turn_into_gifting(gamedata: &Gamedata, confirmation: &mut Confirmation) {
    let local = |key: &str| gamedata.texts.get(key).unwrap_or_default();
    confirmation.turn_into_gifting(&local(GIFT_BUTTON), &local(GIFT_TITLE));
}

impl Catalog {
    pub(super) fn buy(&mut self, ctx: &mut Ctx, gift: bool) {
        if !self.buy_pet(ctx, gift) {
            self.confirm(ctx, gift);
        }
    }

    fn affordable(&self, ctx: &mut Ctx, price: Price) -> bool {
        let shortage = if price.credits > ctx.state.wallet.credits {
            Some(Shortage::Credits)
        } else if price.points > 0 && price.points_type != SILVER && price.points > ctx.state.wallet.points(price.points_type) {
            Some(Shortage::Points(price.points_type))
        } else {
            None
        };
        let alert = shortage.and_then(|shortage| Some(shortage.alert(&ctx.state.boot.as_ref()?.gamedata)));
        match alert {
            Some(alert) => {
                ctx.emit(alert);
                false
            }
            None => true,
        }
    }

    fn selling_page(&self, page_id: i32, offer_id: i32) -> i32 {
        if page_id != SEARCH_PAGE {
            return page_id;
        }
        let Some(nav) = self.navigation.as_ref() else { return page_id };
        let path = nav.find(|node| node.visible && node.offer_ids.contains(&offer_id));
        path.and_then(|path| nav.node(&path)).map_or(page_id, |node| node.page_id)
    }

    pub(super) fn confirm(&mut self, ctx: &mut Ctx, gift: bool) {
        let (Some(page), Some(index), Some(boot)) = (self.page.as_ref(), self.selected, ctx.state.boot.clone()) else { return };
        let Some(offer) = page.offers.get(index) else { return };
        if offer.club_level > ctx.state.me.as_ref().map_or(0, |m| m.club_level) {
            ctx.emit(open_center());
            return;
        }
        if let Some(problem) = self.room_ads.missing(offer.id) {
            ctx.emit(alert(AlertKind::Alert, "${roomad.error.title}", problem));
            return;
        }
        if !self.affordable(ctx, Price::of(offer).times(self.quantity())) {
            return;
        }
        let furni = furni_of(&boot.gamedata, offer);
        let name = offer_name(&boot.gamedata, &boot.content.products, offer);
        let class = main_product(offer)
            .filter(|_| furni.is_some())
            .and_then(|p| item_class(&boot.gamedata.furnidata, p.kind == WALL, p.class_id, &p.extra))
            .unwrap_or_default();
        let pictures = Pictures::new(&boot, &ctx.state.assets.aliases);
        let picture = match product_image(&offer.localization) {
            Some(image) => Picture::Asset(format!("{}{image}.gif", catalogue_url(&boot.gamedata))),
            None if furni.is_some() => Picture::Empty,
            None => self.pet_picture().unwrap_or_else(|| pictures.preview(offer, Stance::Waving)),
        };
        let purchase = Purchase {
            page_id: self.selling_page(page.page_id, offer.id),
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
            &boot.gamedata,
            screen,
        );
        if let Some(asset) = picture.asset() {
            confirmation.show_picture(asset);
        }
        self.confirmation_drawing.clear();
        self.confirmation_drawing.show(IMAGE_SLOT.to_string(), picture);
        if gift {
            turn_into_gifting(&boot.gamedata, &mut confirmation);
        }
        self.close_confirmation(ctx);
        self.release_other_purchase(ctx, confirmation.purchase.offer_id);
        self.confirmation = Some(confirmation);
    }

    fn gift_club_offer(&mut self, ctx: &mut Ctx, offer: &ClubOffer) {
        let (Some(page), Some(boot)) = (self.page.as_ref(), ctx.state.boot.clone()) else { return };
        let purchase = Purchase {
            page_id: page.page_id,
            offer_id: offer.id,
            extra: String::new(),
            quantity: 1,
            class: String::new(),
            color: 0,
        };
        let mut confirmation = Confirmation::new(
            &boot.content.ui.catalog,
            purchase,
            &offer.product_code,
            Price { credits: offer.credits, points: offer.points, points_type: offer.points_type },
            None,
            &boot.gamedata,
            ctx.state.screen.size(),
        );
        turn_into_gifting(&boot.gamedata, &mut confirmation);
        self.close_confirmation(ctx);
        self.confirmation = Some(confirmation);
    }

    pub(super) fn answer(&mut self, ctx: &mut Ctx, answer: Answer) {
        let Some(confirmation) = self.confirmation.as_mut() else { return };
        match answer {
            Answer::Cancel => {
                self.close_confirmation(ctx);
                self.release_purchase(ctx);
            }
            Answer::Disclaimer if !confirmation.pending => confirm::toggle_disclaimer(&mut confirmation.window),
            Answer::Buy if !confirm::accepted(&confirmation.window) || ctx.time() < confirmation.ready_at => {}
            Answer::Buy if confirmation.gift => self.open_gift(ctx),
            Answer::Buy if !confirmation.pending => {
                confirmation.send();
                self.shop_drag.bought();
                let p = confirmation.purchase.clone();
                if let Some(order) = self.room_ads.order(p.page_id, p.offer_id, ctx.time() * 1000.0) {
                    ctx.post(&order);
                    return;
                }
                ctx.send("PurchaseFromCatalog", |w| {
                    w.int(p.page_id).int(p.offer_id).str(&p.extra).int(p.quantity);
                });
            }
            Answer::Buy | Answer::Disclaimer => {}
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
        if self.club.press(ctx, x, y) || self.market.press(ctx, x, y) {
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
                self.grabbed = Some(Grabbed::Offer(i));
            }
            Some(Click::Featured(i)) => self.follow(ctx, i),
            None if view.window.rect_of(CANVAS_HOLDER).is_some_and(|r| r.contains(x, y)) => self.grabbed = Some(Grabbed::Preview),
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
        let club_window = self.view.as_mut().filter(|_| self.mode == CatalogType::Normal).map(|v| &mut v.window);
        if self.club.click_overlay(ctx, x, y, club_window) {
            self.dirty = true;
            return;
        }
        if let Some(view) = self.view.as_mut() {
            let handled = self.market.click_overlay(ctx, x, y, &mut view.window);
            self.dirty |= std::mem::take(&mut self.market.changed);
            if handled {
                return;
            }
        }
        if self.click_guild_popup(ctx, x, y) || self.click_breed_popup(ctx, x, y) || self.click_widgets(ctx, x, y) {
            self.dirty = true;
            return;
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
        if self.mode == CatalogType::Normal
            && let Some(request) = self.club.click(ctx, &view.window, x, y)
        {
            if let Request::Gift(offer) = request {
                self.gift_club_offer(ctx, &offer);
            }
            return;
        }
        if self.mode == CatalogType::Normal
            && let Some(view) = self.view.as_mut()
            && let Some(path) = view.window.hit(x, y)
            && self.special.click(ctx, view, &path)
        {
            self.dirty = true;
            return;
        }
        let Some(view) = self.view.as_ref() else { return };
        if let Some(link) = view.page_texts.link_at(&view.window, x, y) {
            ctx.emit(Event::ClientLink(link));
            return;
        }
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
            Some(Click::Buy) if self.can_buy() => self.buy(ctx, false),
            Some(Click::Gift) if view.window.root.find("gift_button").is_some_and(|b| b.state != State::Disabled) => {
                gifting::log_event(ctx, "click", gifting::BUY_AS_GIFT);
                self.buy(ctx, true);
            }
            Some(Click::Rotate(left)) => self.rotate(ctx, left),
            Some(Click::PreviewAction) => self.change_avatar_action(ctx),
            Some(Click::PreviewZoom) => self.toggle_avatar_zoom(),
            Some(Click::VoucherField) => ctx.state.focus = Some(Focus::new(NAME, VOUCHER_FIELD, self.voucher.clone())),
            Some(Click::Redeem) => {
                let code = std::mem::take(&mut self.voucher);
                self.redeem(ctx, &code);
            }
            Some(Click::Quantity) => self.focus_quantity(ctx),
            Some(Click::Listen) if !view.window.is_disabled_at(x, y) => {
                if let Some(songs) = self.songs.as_mut() {
                    songs.play(ctx);
                }
            }
            Some(Click::Inscription) => self.focus_inscription(ctx),
            Some(Click::Model(next)) => self.trophy_step(ctx, TrophyStep::Model(next)),
            Some(Click::Colour(i)) if self.pick_pet_colour(ctx, i) => {}
            Some(Click::Colour(i)) if self.recolor.is_some() => self.pick_colour(i),
            Some(Click::Colour(i)) if self.shelf.groups_colours() => self.pick_group_colour(ctx, i),
            Some(Click::Colour(i)) => self.trophy_step(ctx, TrophyStep::Grade(i)),
            Some(Click::Surface(group)) => self.show_surface(ctx, group),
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
            Some(Click::Subscription(click)) => Self::click_subscription(ctx, click),
            Some(Click::Buy | Click::Gift | Click::Listen | Click::Offer(_) | Click::Featured(_)) | None => {}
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
        self.club.hover(x, y);
        self.room_ads.hover(x, y);
        self.hover_guild_popup(x, y);
        self.hover_breed_popup(x, y);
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
