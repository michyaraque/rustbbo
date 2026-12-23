use std::collections::VecDeque;
use std::time::Duration;

use plugins::events::{Event, MarketFound, MarketPrices, MarketSales};
use plugins::market::{MarketDay, MarketOffer, MarketOrder, MarketSearch, Sale, SaleState};
use plugins::room::FurniClass;
use proto::messages::{GetMarketplaceOffers, MarketplaceItemStats, MarketplaceOffers, MarketplaceOwnOffers, OfferItem, OfferSource};
use proto::wire::{Reader, WireResult};

use super::about;
use crate::host::State;
use crate::modules::client_plugins::desk::things::{class_with_type, poster_code};

const FOUND: &str = "MarketPlaceOffers";
const SALES: &str = "MarketPlaceOwnOffers";
const MOST: usize = 32;
const MINUTE: u64 = 60;
const ANY_PRICE: i32 = -1;

fn sort(order: MarketOrder) -> i32 {
    match order {
        MarketOrder::Expensive => 1,
        MarketOrder::MostSold => 3,
        MarketOrder::LeastSold => 4,
        MarketOrder::MostOffers => 5,
        MarketOrder::FewestOffers => 6,
        _ => 2,
    }
}

/// The number the hotel gives to each kind of sale.
pub fn category(state: SaleState) -> i32 {
    match state {
        SaleState::Sold => 2,
        SaleState::Expired => 3,
        _ => 1,
    }
}

fn state_of(category: i32) -> SaleState {
    SaleState::ALL.iter().copied().find(|&state| self::category(state) == category).unwrap_or(SaleState::Waiting)
}

pub fn request(search: &MarketSearch) -> GetMarketplaceOffers {
    GetMarketplaceOffers {
        min_price: search.least.unwrap_or(ANY_PRICE),
        max_price: search.most.unwrap_or(ANY_PRICE),
        query: search.name.clone(),
        sort: sort(search.order),
        combine_uniques: true,
        source: OfferSource::All,
    }
}

fn search_of(request: GetMarketplaceOffers) -> MarketSearch {
    let price = |price: i32| Some(price).filter(|price| *price > ANY_PRICE);
    let order = MarketOrder::ALL.iter().copied().find(|&order| sort(order) == request.sort).unwrap_or(MarketOrder::Cheap);
    MarketSearch { name: request.query, least: price(request.min_price), most: price(request.max_price), order }
}

/// What is sold: the kind of its number, or the poster.
fn sold(state: &State, type_id: i32, item: &OfferItem) -> FurniClass {
    let poster = item.extra().parse().map(poster_code).unwrap_or_default();
    class_with_type(state, type_id, is_wall(item), &poster)
}

fn is_wall(item: &OfferItem) -> bool {
    matches!(item, OfferItem::Wall { .. })
}

/// The answers of the marketplace do not say what was asked, but they arrive in the same order: this is what was asked.
#[derive(Default)]
pub struct Market {
    searches: VecDeque<MarketSearch>,
    sales: VecDeque<i32>,
}

/// Whether an answer has to be taken out of the line even when no plugin waits for it.
pub fn is_in_line(name: &str) -> bool {
    matches!(name, FOUND | SALES)
}

fn queue<T>(line: &mut VecDeque<T>, asked: T) {
    if line.len() >= MOST {
        line.pop_front();
    }
    line.push_back(asked);
}

impl Market {
    pub fn sent(&mut self, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "GetMarketplaceOffers" => queue(&mut self.searches, search_of(GetMarketplaceOffers::parse(r)?)),
            "GetMarketplaceOwnOffers" => queue(&mut self.sales, r.int()?),
            _ => {}
        }
        Ok(())
    }

    pub fn answer(&mut self, state: &State, name: &str, r: &mut Reader) -> WireResult<Option<(i32, Event)>> {
        Ok(match name {
            FOUND => {
                let Some(search) = self.searches.pop_front() else { return Ok(None) };
                let found = MarketplaceOffers::parse(r)?.offers.into_iter().filter(|offer| !offer.item.is_nft()).map(|offer| {
                    let FurniClass { name, code: class, on_wall: is_wall, .. } = sold(state, offer.furni_id, &offer.item);
                    let (price, average, count) = (offer.price, offer.average_price, offer.offer_count);
                    MarketOffer { id: offer.offer_id, name, class, is_wall, price, average, count }
                });
                Some((about(&search), MarketFound { offers: found.collect(), search }.into()))
            }
            "MarketplaceItemStats" => {
                let stats = MarketplaceItemStats::parse(r)?;
                let Some((category, type_id)) = stats.furni else { return Ok(None) };
                let is_wall = category == proto::messages::GetMarketplaceItemStats::WALL;
                let FurniClass { name, code: class, .. } = class_with_type(state, type_id, is_wall, "");
                let days = stats.history.iter().map(|&(day, average, sold)| MarketDay { ago: day.saturating_abs(), average, sold });
                let (average, lowest, offers) = (stats.average_price, stats.lowest_current_price, stats.offer_count);
                Some((about(&(category, type_id)), MarketPrices { name, class, average, lowest, offers, days: days.collect() }.into()))
            }
            SALES => {
                let Some(category) = self.sales.pop_front() else { return Ok(None) };
                let mine = MarketplaceOwnOffers::parse(r)?;
                let offers = mine.offers.iter().map(|offer| {
                    let FurniClass { name, code: class, .. } = sold(state, offer.furni_id, &offer.item);
                    let time_left = Duration::from_secs(u64::try_from(offer.time_left_minutes).unwrap_or_default() * MINUTE);
                    Sale { id: offer.offer_id, name, class, price: offer.price, state: state_of(offer.status), time_left }
                });
                let sales = MarketSales { state: state_of(category), credits: mine.credits_waiting, offers: offers.collect() };
                Some((category, sales.into()))
            }
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::Outgoing;

    use super::*;
    use crate::engine::Engine;
    use crate::host::Settings;
    use crate::modules::client_plugins::translate::body_of;

    #[test]
    fn each_answer_is_for_the_search_that_was_sent_before() {
        let state = Engine::new(Settings::default(), |_| {}).state;
        let mut market = Market::default();
        assert_eq!((request(&MarketSearch::named("")).min_price, request(&MarketSearch::named("")).max_price), (-1, -1));
        let throne = MarketSearch { most: Some(500), ..MarketSearch::named("throne") };
        let chair = MarketSearch { order: MarketOrder::MostSold, ..MarketSearch::named("chair") };
        for search in [&throne, &chair] {
            let body = body_of(|w| request(search).write(w));
            market.sent("GetMarketplaceOffers", &mut Reader::new(&body)).expect("a message");
        }
        let empty = body_of(|w| MarketplaceOffers { offers: Vec::new(), total: 0 }.write(w));
        let mut next = || market.answer(&state, "MarketPlaceOffers", &mut Reader::new(&empty)).expect("a message");
        for search in [throne, chair] {
            assert_eq!(next(), Some((about(&search), MarketFound { search, offers: Vec::new() }.into())));
        }
        assert_eq!(next(), None);
    }

    #[test]
    fn every_state_and_order_has_its_number() {
        assert!(SaleState::ALL.iter().all(|&state| state_of(category(state)) == state));
        assert!(
            MarketOrder::ALL.iter().all(|&order| search_of(request(&MarketSearch { order, ..MarketSearch::named("") })).order == order)
        );
    }
}
