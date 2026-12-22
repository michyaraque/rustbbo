use proto::messages::NotificationDialog;

use crate::engine::browser;
use crate::session::builders_club::{BuilderInsert, InsertSource, Membership, MembershipChange, PlaceableStatus, room_facts};
use crate::host::{Ctx, Event, Placement};
use crate::content::localization::fill;
use crate::modules::game_messenger::time::friendly_key;

use super::Catalog;
use super::mode::CatalogType;
use super::price::Price;
use super::product::{CLUB, EFFECT, FLOOR, Pricing, WALL, main_product, offer_name, pricing};
use super::search::SEARCH_PAGE;
use super::shop_drag::Grabbed;
use super::view::{BuilderError, BuilderWidget, ListEntry, SubscriptionButtons, SubscriptionClick};

const DRAG_AND_DROP: &str = "catalog.drag_and_drop";
const TRY_PAGE: &str = "builders_club.try_page";
const SUBSCRIPTION_PAGE: &str = "web.shop.subscription.relativeUrl";
const BUY_MEMBERSHIP_PAGE: &str = "builders_club.buy_membership_page";
const SOLD_LIMITED: &str = "sold_ltd_items";
const HIGHLIGHT_OPEN: &str = "<font color=\"#ff8d00\"><b>";
const HIGHLIGHT_CLOSE: &str = "</b></font>";
const FRIENDLY_THRESHOLD: f64 = 3.0;

fn highlight(text: &str) -> String {
    format!("{HIGHLIGHT_OPEN}{text}{HIGHLIGHT_CLOSE}")
}

fn status_key(membership: Membership) -> &'static str {
    match membership {
        Membership::Member => "builder.header.status.member",
        Membership::Grace => "builder.header.status.grace",
        Membership::Trial => "builder.header.status.trial",
    }
}

fn change_notification(change: MembershipChange) -> &'static str {
    match change {
        MembershipChange::InGrace => "builders_club.membership_in_grace",
        MembershipChange::Expired => "builders_club.membership_expired",
    }
}

fn error_of(status: PlaceableStatus) -> BuilderError {
    let (icon, key) = match status {
        PlaceableStatus::Okay | PlaceableStatus::MissingOffer => return BuilderError::Hidden,
        PlaceableStatus::FurniLimitReached => ("icons_builder_error_furnilimit", "${builder.placement_widget.error.limit_reached}"),
        PlaceableStatus::NotInRoom => ("icons_builder_error_notroom", "${builder.placement_widget.error.not_in_room}"),
        PlaceableStatus::NotRoomOwnerOrGroupAdmin => ("icons_builder_error_room", "${builder.placement_widget.error.not_group_admin}"),
        PlaceableStatus::GuildRoom => ("icons_builder_error_grouproom", "${builder.placement_widget.error.group_room}"),
        PlaceableStatus::VisitorsInRoom => ("icons_builder_error_userinroom", "${builder.placement_widget.error.visitors}"),
    };
    BuilderError::Shown { icon, message: key.to_string() }
}

impl Catalog {
    fn text(ctx: &Ctx, key: &str) -> String {
        let Some(boot) = ctx.state.boot.as_ref() else { return String::new() };
        ui::layout::localize(key, |k| boot.gamedata.texts.get(k))
    }

    fn friendly(ctx: &Ctx, seconds: f64) -> String {
        let (key, amount) = friendly_key(seconds, "", FRIENDLY_THRESHOLD);
        fill(&Self::text(ctx, &format!("${{{key}}}")), "amount", &amount.to_string())
    }

    pub(super) fn builder_tick(&mut self, ctx: &mut Ctx) {
        self.builder_placement_ended(ctx);
        self.purchase_carry_ended(ctx);
        let now = ctx.time();
        let club = &ctx.state.builders_club;
        let tick = if club.near_expiry(now) { (now * 2.0) as i64 } else { 0 };
        let key = (club.revision, tick);
        if self.builder_seen == Some(key) {
            return;
        }
        self.builder_seen = Some(key);
        let (membership, change) = ctx.state.builders_club.refresh(now);
        if let Some(change) = change {
            let kind = change_notification(change).to_string();
            ctx.emit(Event::NotificationDialog(NotificationDialog { kind, parameters: Vec::new() }));
        }
        if self.mode != CatalogType::Builder {
            return;
        }
        let club = &ctx.state.builders_club;
        let status = Self::text(ctx, &format!("${{{}}}", status_key(membership)));
        let duration = match membership {
            Membership::Member => Self::friendly(ctx, club.seconds_left(now)),
            Membership::Grace => Self::friendly(ctx, club.seconds_left_with_grace(now)),
            Membership::Trial => status.clone(),
        };
        let title = fill(&Self::text(ctx, "${builder.header.title}"), "bcstatus", &status);
        let membership_text = fill(&Self::text(ctx, "${builder.header.status.membership}"), "duration", &highlight(&duration));
        let limit = fill(&Self::text(ctx, "${builder.header.status.limit}"), "count", &highlight(&club.furni_count.to_string()));
        let limit = fill(&limit, "limit", &highlight(&club.furni_limit().to_string()));
        if let (Some(view), Some(boot)) = (self.view.as_mut(), ctx.state.boot.as_ref()) {
            view.set_builder_header(&boot.content.ui, &mut ctx.state.text, &title, &membership_text, &limit);
        }
        self.refresh_subscription(ctx);
        self.refresh_builder_widget(ctx);
        self.dirty = true;
    }

    pub(super) fn selected_offer(&self) -> Option<&proto::messages::CatalogOffer> {
        self.selected.and_then(|i| self.page.as_ref()?.offers.get(i))
    }

    fn offer_status(&self, ctx: &Ctx) -> PlaceableStatus {
        ctx.state.builders_club.offer_status(self.selected_offer().is_some(), room_facts(ctx.state), ctx.time())
    }

    pub(super) fn refresh_builder_widget(&mut self, ctx: &Ctx) {
        if self.mode != CatalogType::Builder {
            return;
        }
        let status = self.offer_status(ctx);
        let error = match error_of(status) {
            BuilderError::Shown { icon, message } => BuilderError::Shown { icon, message: Self::text(ctx, &message) },
            hidden => hidden,
        };
        let widget = BuilderWidget { enabled: status == PlaceableStatus::Okay, error };
        if let Some(view) = self.view.as_mut() {
            view.set_builder_widget(&widget);
        }
    }

    fn refresh_subscription(&mut self, ctx: &Ctx) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let variable = |k: &str| boot.gamedata.variables.get(k).unwrap_or_default();
        let try_page = variable(TRY_PAGE);
        let navigation = if self.mode == CatalogType::Builder { &self.navigation } else { self.parked.navigation() };
        let exists = navigation.as_ref().is_some_and(|n| n.find(|node| node.page_name == try_page).is_some());
        let member = ctx.state.builders_club.seconds_left(ctx.time()) > 0.0;
        let buttons = SubscriptionButtons::of(member, exists, !variable(BUY_MEMBERSHIP_PAGE).is_empty());
        if let Some(view) = self.view.as_mut() {
            view.set_subscription(buttons);
        }
    }

    pub(super) fn builder_page_shown(&mut self, ctx: &Ctx) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let member = ctx.state.builders_club.seconds_left(ctx.time()) > 0.0;
        let entries: Vec<ListEntry> = self
            .page
            .iter()
            .flat_map(|p| &p.offers)
            .map(|o| ListEntry { header: offer_name(&boot.gamedata, &boot.content.products, o), price: Price::of(o), enabled: member })
            .collect();
        if let Some(view) = self.view.as_mut() {
            view.set_builder_list(&entries, member);
        }
        self.refresh_subscription(ctx);
        self.refresh_builder_widget(ctx);
    }

    pub(super) fn try_builder(&mut self, ctx: &mut Ctx) {
        let page = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(TRY_PAGE)).unwrap_or_default();
        self.open_catalog_page(ctx, &page, CatalogType::Builder);
    }

    pub(super) fn click_subscription(ctx: &Ctx, click: SubscriptionClick) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let page = match click {
            SubscriptionClick::Subscribe => SUBSCRIPTION_PAGE,
            SubscriptionClick::SubscribeByPhone => BUY_MEMBERSHIP_PAGE,
        };
        browser::open_site_page(&boot.gamedata.variables, page);
    }

    pub(super) fn builder_buy(&mut self, ctx: &mut Ctx, index: usize) {
        if self.page.as_ref().is_none_or(|p| index >= p.offers.len()) {
            return;
        }
        self.selected = Some(index);
        self.extra.clear();
        self.buy(ctx, false);
    }

    fn draggable(&self, ctx: &Ctx) -> bool {
        let Some(boot) = ctx.state.boot.as_ref() else { return false };
        let enabled = boot.gamedata.variables.get(DRAG_AND_DROP).is_some_and(|v| matches!(v.as_str(), "1" | "true"));
        let Some(offer) = self.selected_offer() else { return false };
        let product = main_product(offer);
        enabled
            && ctx.state.room.is_some()
            && self.page.as_ref().is_some_and(|p| p.layout != SOLD_LIMITED)
            && match self.mode {
                CatalogType::Normal => super::shop_drag::may_place(ctx),
                CatalogType::Builder => self.offer_status(ctx) == PlaceableStatus::Okay,
            }
            && !matches!(pricing(offer), Pricing::Bundle | Pricing::Multi)
            && product.is_some_and(|p| p.kind != EFFECT && p.kind != CLUB)
    }

    pub(super) fn request_mover(&mut self, ctx: &mut Ctx, keep: bool) {
        if !self.draggable(ctx) {
            return;
        }
        if self.mode == CatalogType::Normal {
            self.carry_purchase(ctx);
            return;
        }
        let Some(offer) = self.selected_offer() else { return };
        let Some(product) = main_product(offer) else { return };
        let wall = match product.kind.as_str() {
            FLOOR => false,
            WALL => true,
            _ => return,
        };
        let recoloured = self.recolor.as_ref().is_some_and(|r| !r.colours.is_empty());
        let extra = if recoloured { self.extra.clone() } else { product.extra.clone() };
        let (offer_id, type_id) = (offer.id, product.class_id);
        let mut page_id = self.page.as_ref().map_or(-1, |p| p.page_id);
        if page_id == SEARCH_PAGE
            && let Some(nav) = self.navigation.as_ref()
            && let Some(node) = nav.find(|n| n.visible && n.offer_ids.contains(&offer_id)).and_then(|p| nav.node(&p))
        {
            page_id = node.page_id;
        }
        ctx.state.builders_club.insert = Some(BuilderInsert { source: InsertSource::Catalog, page_id, offer_id, extra, keep });
        ctx.state.placing = Some(Placement::Builder { offer_id, type_id, wall });
        self.visible = false;
        self.placement.begin();
    }

    pub(super) fn drag_offer_out(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(grabbed) = self.grabbed else { return };
        let inside = self.view.as_ref().is_some_and(|view| {
            let source = match grabbed {
                Grabbed::Offer(index) => view.window.rect_of(&super::view::offer_slot_cell(index)),
                Grabbed::Preview => view.window.rect_of(super::input::CANVAS_HOLDER),
            };
            source.is_some_and(|r| r.contains(x, y))
        });
        if inside {
            return;
        }
        self.grabbed = None;
        let club = ctx.state.me.as_ref().map_or(0, |m| m.club_level);
        if self.selected_offer().is_some_and(|o| club >= o.club_level) {
            self.request_mover(ctx, false);
        }
    }

    fn builder_placement_ended(&mut self, ctx: &mut Ctx) {
        if !self.placement.finished(matches!(ctx.state.placing, Some(Placement::Builder { .. }))) {
            return;
        }
        ctx.state.builders_club.insert = None;
        self.toggle_catalog(ctx, CatalogType::Builder, false, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placement_errors_use_the_reference_icons() {
        assert_eq!(error_of(PlaceableStatus::Okay), BuilderError::Hidden);
        assert_eq!(error_of(PlaceableStatus::MissingOffer), BuilderError::Hidden);
        let BuilderError::Shown { icon, message } = error_of(PlaceableStatus::VisitorsInRoom) else { panic!("error expected") };
        assert_eq!((icon, message.as_str()), ("icons_builder_error_userinroom", "${builder.placement_widget.error.visitors}"));
        assert_eq!(highlight("3"), "<font color=\"#ff8d00\"><b>3</b></font>");
    }
}
