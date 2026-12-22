use proto::messages::{CatalogOffer, LimitedEdition};
use ui::layout::Node;

use super::attach;
use crate::host::Ctx;
use crate::imaging::item_overlay::Mark;
use crate::modules::game_catalog::Catalog;
use crate::modules::game_catalog::product::{Pricing, main_product, pricing};
use crate::modules::game_catalog::search::SEARCH_PAGE;

const LIMITED: &str = "limitedItemWidget";
const SUPPLY: &str = "unique_item_overlay_container";
const SOLD: &str = "soldLtdItemsWidget";
const SOLD_VIEW: &str = "sold_ltd_items_widget";
const SOLD_LAYOUT: &str = "sold_ltd_items";
const SOLD_PAGE: &str = "limited_sold";
const REFRESH_SECONDS: f64 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SupplyRefresh {
    offer_id: i32,
    due: f64,
}

pub fn prepare(ctx: &mut Ctx, page: &mut Node) {
    if attach(ctx, page, SOLD, SOLD_VIEW)
        && let Some(sold) = page.find_mut(SOLD)
    {
        sold.visible = false;
    }
}

fn limited(offer: &CatalogOffer) -> Option<&LimitedEdition> {
    main_product(offer).filter(|_| pricing(offer) == Pricing::Single)?.limited.as_ref()
}

pub fn sold_out(offer: &CatalogOffer) -> bool {
    limited(offer).is_some_and(|limited| limited.items_left == 0)
}

impl Catalog {
    pub(super) fn show_supply(&mut self, ctx: &Ctx) {
        let (Some(view), Some(page)) = (self.view.as_mut(), self.page.as_ref()) else { return };
        let offer = self.selected.and_then(|index| page.offers.get(index));
        let edition = offer.and_then(limited);
        view.window.show(LIMITED, edition.is_some());
        if let (Some(edition), Some(overlays), Some(widget)) =
            (edition, ctx.state.item_overlays.as_ref(), view.window.node_mut(LIMITED).and_then(|holder| holder.find_mut(SUPPLY)))
        {
            overlays.mark(widget, Some(Mark::Supply { left: edition.items_left, series: edition.series_size }));
        }
        let watched = offer.filter(|_| edition.is_some()).map(|offer| offer.id);
        if watched != self.widgets.supply.map(|supply| supply.offer_id) {
            self.widgets.supply = watched.map(|offer_id| SupplyRefresh { offer_id, due: ctx.time() });
        }
        let Some(offer) = offer.filter(|_| view.has(SOLD)) else { return };
        let retired = page.page_id == SEARCH_PAGE
            && self
                .navigation
                .as_ref()
                .is_some_and(|nav| nav.find(|node| node.page_name.contains(SOLD_PAGE) && node.offer_ids.contains(&offer.id)).is_some());
        self.widgets.withheld = main_product(offer).is_some() && (retired || page.layout == SOLD_LAYOUT || sold_out(offer));
        view.window.show(SOLD, self.widgets.withheld);
        view.window.arrange();
    }

    pub(super) fn refresh_supply(&mut self, ctx: &mut Ctx) {
        let now = ctx.time();
        let Some(supply) = self.widgets.supply.as_mut().filter(|supply| self.visible && now >= supply.due) else { return };
        supply.due = now + REFRESH_SECONDS;
        let offer_id = supply.offer_id;
        ctx.send("GetProductOffer", |w| {
            w.int(offer_id);
        });
    }

    pub(in crate::modules::game_catalog) fn supply_received(&mut self, ctx: &Ctx, answer: &CatalogOffer) {
        let Some(left) = main_product(answer).and_then(|product| product.limited.as_ref()).map(|limited| limited.items_left) else {
            return;
        };
        let Some(page) = self.page.as_mut() else { return };
        let Some(index) = page.offers.iter().position(|offer| offer.id == answer.id) else { return };
        let Some(limited) = page.offers[index].products.first_mut().and_then(|product| product.limited.as_mut()) else { return };
        if std::mem::replace(&mut limited.items_left, left) != left && self.selected == Some(index) {
            self.widgets_selected(ctx);
            self.dirty = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::CatalogProduct;

    use super::*;

    fn offer(items_left: i32) -> CatalogOffer {
        let product = CatalogProduct {
            kind: "s".into(),
            count: 1,
            limited: Some(LimitedEdition { series_size: 50, items_left }),
            ..CatalogProduct::default()
        };
        CatalogOffer { products: vec![product], ..CatalogOffer::default() }
    }

    #[test]
    fn a_limited_offer_is_sold_out_without_items_left() {
        assert!(sold_out(&offer(0)) && !sold_out(&offer(3)));
        assert!(!sold_out(&CatalogOffer::default()));
    }
}
