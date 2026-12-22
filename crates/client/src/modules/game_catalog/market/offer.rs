use assets::gamedata::{FurniType, Gamedata};
use proto::messages::{MarketplaceOffer, OFFER_FLOOR, OFFER_WALL, OfferItem, OwnOffer, PrivateOffer};

use crate::imaging::furni_image::item_class;
use crate::search::fuzzy::{Match, Query};

const POSTER: &str = "poster";

#[derive(Debug, Clone, PartialEq)]
pub struct MarketOffer {
    pub offer_id: i32,
    pub furni_id: i32,
    pub item: OfferItem,
    pub price: i32,
    pub status: i32,
    pub average_price: i32,
    pub offer_count: i32,
    pub time_left_minutes: i32,
    pub status_time: Option<i64>,
}

impl From<&MarketplaceOffer> for MarketOffer {
    fn from(o: &MarketplaceOffer) -> Self {
        Self {
            offer_id: o.offer_id,
            furni_id: o.furni_id,
            item: o.item.clone(),
            price: o.price,
            status: o.status,
            average_price: o.average_price,
            offer_count: o.offer_count,
            time_left_minutes: o.time_left_minutes,
            status_time: None,
        }
    }
}

impl From<&OwnOffer> for MarketOffer {
    fn from(o: &OwnOffer) -> Self {
        Self {
            offer_id: o.offer_id,
            furni_id: o.furni_id,
            item: o.item.clone(),
            price: o.price,
            status: o.status,
            average_price: o.average_price,
            offer_count: -1,
            time_left_minutes: o.time_left_minutes,
            status_time: o.status_time,
        }
    }
}

impl From<&PrivateOffer> for MarketOffer {
    fn from(o: &PrivateOffer) -> Self {
        Self {
            offer_id: o.offer_id,
            furni_id: o.furni_id,
            item: o.item.clone(),
            price: o.price,
            status: o.status,
            average_price: o.average_price,
            offer_count: 1,
            time_left_minutes: o.time_left_minutes,
            status_time: None,
        }
    }
}

impl MarketOffer {
    pub fn is_nft(&self) -> bool {
        self.item.is_nft()
    }

    pub fn serial(&self) -> i32 {
        self.item.serial().map_or(0, |(serial, _)| serial)
    }

    pub fn is_unique(&self) -> bool {
        self.serial() > 0
    }

    pub fn furni<'a>(&self, gamedata: &'a Gamedata) -> Option<&'a FurniType> {
        match self.item.furni_type() {
            OFFER_FLOOR => gamedata.furnidata.floor(self.furni_id),
            OFFER_WALL => gamedata.furnidata.wall(self.furni_id),
            _ => None,
        }
    }

    pub fn is_poster(&self, gamedata: &Gamedata) -> bool {
        matches!(self.item, OfferItem::Wall { .. }) && gamedata.furnidata.wall(self.furni_id).is_some_and(|f| &*f.classname == POSTER)
    }

    pub fn name(&self, gamedata: &Gamedata) -> String {
        if self.is_poster(gamedata) {
            return gamedata.texts.get(&format!("poster_{}_name", self.item.extra())).unwrap_or_default();
        }
        self.furni(gamedata).map(|f| f.name.to_string()).unwrap_or_default()
    }

    pub fn find(&self, query: &mut Query, gamedata: &Gamedata) -> Option<Match> {
        query.find_in([&*self.name(gamedata)], [&*self.description(gamedata)])
    }

    pub fn description(&self, gamedata: &Gamedata) -> String {
        if self.is_poster(gamedata) {
            return gamedata.texts.get(&format!("poster_{}_desc", self.item.extra())).unwrap_or_default();
        }
        self.furni(gamedata).map(|f| f.description.to_string()).unwrap_or_default()
    }

    pub fn class(&self, gamedata: &Gamedata) -> Option<String> {
        self.furni(gamedata)?;
        item_class(&gamedata.furnidata, self.item.furni_type() == OFFER_WALL, self.furni_id, self.item.extra())
    }

    pub fn stats_category(&self) -> i32 {
        use proto::messages::GetMarketplaceItemStats as Stats;
        if self.is_unique() {
            Stats::UNIQUE_LIMITED
        } else if self.item.furni_type() == OFFER_WALL && !self.is_nft() {
            Stats::WALL
        } else {
            Stats::FLOOR
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::StuffData;

    fn offer(item: OfferItem) -> MarketOffer {
        MarketOffer {
            offer_id: 1,
            furni_id: 2,
            item,
            price: 3,
            status: 1,
            average_price: 0,
            offer_count: 1,
            time_left_minutes: 10,
            status_time: None,
        }
    }

    #[test]
    fn stats_category_follows_uniqueness_then_placement() {
        let floor = offer(OfferItem::Floor { data: StuffData::default(), used: None });
        assert_eq!(floor.stats_category(), 1);
        assert_eq!(offer(OfferItem::Wall { extra: "3".into() }).stats_category(), 2);
        let unique = offer(OfferItem::Unique { serial: 4, series: 9 });
        assert!(unique.is_unique());
        assert_eq!(unique.stats_category(), 3);
    }
}
