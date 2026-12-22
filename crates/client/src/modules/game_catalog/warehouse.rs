use assets::gamedata::{Furnidata, NO_OFFER};
use proto::messages::{CatalogOffer, CatalogPage};

use super::Catalog;
use super::mode::{CatalogType, Requested};
use super::product::{FLOOR, WALL, main_product};
use crate::host::Ctx;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sought {
    pub type_id: i32,
    pub wall: bool,
}

struct Listing {
    offers: [i32; 2],
    name: String,
}

impl Sought {
    fn listing(self, furnidata: &Furnidata) -> Option<Listing> {
        let furni = if self.wall { furnidata.wall(self.type_id) } else { furnidata.floor(self.type_id) }?;
        Some(Listing { offers: [furni.bc_offer_id, furni.offer_id], name: furni.name.to_string() })
    }

    fn is_sold_as(self, offer: &CatalogOffer) -> bool {
        let kind = if self.wall { WALL } else { FLOOR };
        main_product(offer).is_some_and(|product| product.kind == kind && product.class_id == self.type_id)
    }

    fn position(self, page: &CatalogPage) -> Option<usize> {
        page.offers.iter().position(|offer| self.is_sold_as(offer))
    }
}

impl Catalog {
    pub(super) fn open_warehouse_furni(&mut self, ctx: &mut Ctx, sought: Sought) {
        self.toggle_catalog(ctx, CatalogType::Builder, true, false);
        if self.navigation.is_some() {
            self.show_warehouse_furni(ctx, sought);
        } else {
            self.requested_page = Some(Requested::Furni(sought));
        }
    }

    pub(super) fn show_warehouse_furni(&mut self, ctx: &mut Ctx, sought: Sought) {
        let listing = ctx.state.boot.as_ref().and_then(|boot| sought.listing(&boot.gamedata.furnidata));
        let Some(Listing { offers, name }) = listing else { return self.open_front_page(ctx) };
        self.sought = Some(sought);
        self.search.reset();
        let listed = [true, false].into_iter().flat_map(|visible_only| offers.map(|offer| (offer, visible_only)));
        for (offer, visible_only) in listed.filter(|(offer, _)| *offer != NO_OFFER) {
            if self.open_offer_page(ctx, offer, visible_only) {
                self.select_sought(ctx);
                return;
            }
        }
        self.search.query.clone_from(&name);
        self.run_search(ctx, &name);
        if self.page.as_ref().is_some_and(|page| page.offers.is_empty()) {
            self.search.reset();
            self.sought = None;
            self.open_front_page(ctx);
        } else {
            self.select_sought(ctx);
        }
    }

    pub(super) fn select_sought(&mut self, ctx: &Ctx) {
        let (Some(sought), Some(page), None) = (self.sought, self.page.as_ref(), self.loading) else { return };
        self.sought = None;
        if let Some(index) = sought.position(page) {
            self.select(ctx, Some(index));
        }
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::CatalogProduct;

    use super::super::search::results_page;
    use super::*;

    #[test]
    fn a_furni_is_found_in_its_page_by_its_type_and_kind() {
        let offer = |kind: &str, class_id: i32| {
            let product = CatalogProduct { kind: kind.into(), class_id, extra: String::new(), count: 1, limited: None };
            CatalogOffer { products: vec![product], ..CatalogOffer::default() }
        };
        let page = CatalogPage { offers: vec![offer(FLOOR, 5), offer(WALL, 7), offer(FLOOR, 7)], ..results_page(&[], CatalogType::Builder.wire()) };
        let position = |type_id, wall| Sought { type_id, wall }.position(&page);
        assert_eq!((position(7, false), position(7, true), position(9, false)), (Some(2), Some(1), None));
    }
}
