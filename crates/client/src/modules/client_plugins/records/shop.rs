use plugins::belongings::{Currency, Price};
use plugins::events::{Event, ShopOffers, ShopPages};
use plugins::market::{Offer, ShopPage};
use proto::messages::{CatalogNode, CatalogOffer, parse_catalog_index, parse_catalog_page};
use proto::wire::{Reader, WireResult};

use super::purse::currency;
use crate::host::State;
use crate::modules::client_plugins::translate::answers::MINE;
use crate::modules::game_catalog::product::{furni_of, offer_name};

pub const NORMAL: &str = "NORMAL";

fn flatten(node: &CatalogNode, parent: Option<i32>, pages: &mut Vec<ShopPage>) {
    let is_page = node.page_id > 0;
    if is_page && node.visible {
        pages.push(ShopPage { id: node.page_id, name: node.localization.clone(), parent, offers: node.offer_ids.len() as u32 });
    }
    let inside = if is_page { Some(node.page_id) } else { parent };
    for child in &node.children {
        flatten(child, inside, pages);
    }
}

fn prices(offer: &CatalogOffer) -> Vec<Price> {
    let points = currency(offer.points_type).map(|currency| (offer.points, currency));
    let all = [Some((offer.credits, Currency::Credits)), points, Some((offer.silver, Currency::Silver))];
    all.into_iter().flatten().filter(|(amount, _)| *amount > 0).map(|(amount, currency)| Price { amount, currency }).collect()
}

fn described(state: &State, page: i32, offer: &CatalogOffer) -> Option<Offer> {
    let boot = state.boot.as_ref()?;
    let product = offer.products.first();
    Some(Offer {
        id: offer.id,
        page,
        name: offer_name(&boot.gamedata, &boot.content.products, offer),
        class: furni_of(&boot.gamedata, offer).map(|furni| furni.classname.to_string()),
        count: product.map_or(1, |product| product.count),
        price: prices(offer),
        is_only_for_the_club: offer.club_level > 0,
        can_be_a_gift: offer.giftable,
        left: product.and_then(|product| product.limited.as_ref()).map(|limited| limited.items_left),
    })
}

pub fn answer(state: &State, name: &str, r: &mut Reader) -> WireResult<Option<(i32, Event)>> {
    Ok(match name {
        "CatalogIndex" => {
            let index = parse_catalog_index(r)?;
            let mut pages = Vec::new();
            flatten(&index.root, None, &mut pages);
            (index.catalog_type == NORMAL).then(|| (MINE, ShopPages { pages }.into()))
        }
        "CatalogPage" => {
            let page = parse_catalog_page(r)?;
            let offers = page.offers.iter().filter_map(|offer| described(state, page.page_id, offer)).collect();
            Some((page.page_id, ShopOffers { page: page.page_id, offers }.into()))
        }
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pages_come_after_the_one_that_has_them() {
        let node = |page_id, visible, children| CatalogNode {
            visible,
            icon: 0,
            page_id,
            page_name: String::new(),
            localization: format!("page {page_id}"),
            offer_ids: vec![1, 2],
            children,
        };
        let root = node(-1, true, vec![node(5, true, vec![node(6, true, vec![]), node(7, false, vec![])]), node(8, true, vec![])]);
        let mut pages = Vec::new();
        flatten(&root, None, &mut pages);
        let found: Vec<_> = pages.iter().map(|page| (page.id, page.parent)).collect();
        assert_eq!(found, [(5, None), (6, Some(5)), (8, None)]);
    }
}
