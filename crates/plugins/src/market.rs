//! What the shop and the marketplace sell.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::api::{Market, Shop};
use crate::belongings::Price;

/// A page of the shop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopPage {
    /// Its number.
    pub id: i32,
    /// What the shop shows in its menu.
    pub name: String,
    /// The number of the page that has it inside.
    pub parent: Option<i32>,
    /// How many offers the hotel says it has.
    pub offers: u32,
}

impl ShopPage {
    /// Opens the shop on it.
    #[track_caller]
    pub fn open(&self) {
        Shop.open(self.id);
    }

    /// Asks for what it sells. It arrives in the event `shop_offers`.
    #[track_caller]
    pub fn ask_offers(&self) {
        Shop.ask_offers(self.id);
    }
}

/// Something the shop sells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    /// Its number.
    pub id: i32,
    /// The number of its page.
    pub page: i32,
    /// Its name, in the language of the hotel.
    pub name: String,
    /// The class of the furni it has, when it is a furni.
    pub class: Option<String>,
    /// How many come together.
    pub count: i32,
    /// What it costs. It can cost several currencies at the same time.
    pub price: Vec<Price>,
    /// Whether only the members of the club can buy it.
    pub is_only_for_the_club: bool,
    /// Whether it can be sent to somebody else.
    pub can_be_a_gift: bool,
    /// How many are left, when there are few.
    pub left: Option<i32>,
}

impl Offer {
    /// Opens the shop on it.
    #[track_caller]
    pub fn open(&self) {
        Shop.open_offer(self.page, self.id);
    }

    /// Opens the window of the client that asks whether to buy it. Only the player can accept it.
    #[track_caller]
    pub fn ask_to_buy(&self) {
        Shop.ask_to_buy(self.page, self.id);
    }
}

choices! {
    /// The order of the offers of the marketplace.
    MarketOrder {
        /// The most expensive first.
        Expensive,
        /// The cheapest first.
        Cheap,
        /// The ones that sell most first.
        MostSold,
        /// The ones that sell least first.
        LeastSold,
        /// The ones with more offers first.
        MostOffers,
        /// The ones with fewer offers first.
        FewestOffers,
    }
}

/// What to look for in the marketplace: `MarketSearch::named("throne")`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MarketSearch {
    /// What to look for in the names.
    pub name: String,
    /// The lowest price, or any.
    pub least: Option<i32>,
    /// The highest price, or any.
    pub most: Option<i32>,
    /// Which ones come first.
    pub order: MarketOrder,
}

impl MarketSearch {
    /// Anything with this in its name, the cheapest first.
    pub fn named(name: impl Into<String>) -> Self {
        Self { name: name.into(), least: None, most: None, order: MarketOrder::Cheap }
    }
}

/// A furni of the marketplace, with its cheapest offer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketOffer {
    /// Its number.
    pub id: i32,
    /// Its name, in the language of the hotel.
    pub name: String,
    /// The name of its kind, the same in every hotel.
    pub class: String,
    /// Whether it hangs on the wall.
    pub is_wall: bool,
    /// In credits.
    pub price: i32,
    /// What it has cost these last days, in credits.
    pub average: i32,
    /// How many are for sale.
    pub count: i32,
}

impl MarketOffer {
    /// Asks how its price has changed. It arrives in the event `market_prices`.
    #[track_caller]
    pub fn ask_prices(&self) {
        Market.ask_prices(&self.class);
    }
}

/// One day of the price of a furni.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketDay {
    /// How many days ago.
    pub ago: i32,
    /// In credits.
    pub average: i32,
    /// How many were sold.
    pub sold: i32,
}

choices! {
    /// What has happened to something you sell.
    SaleState {
        /// Nobody has bought it yet.
        Waiting,
        /// Somebody has bought it.
        Sold,
        /// Its time is over.
        Expired,
    }
}

/// Something you sell in the marketplace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sale {
    /// Its number.
    pub id: i32,
    /// Its name, in the language of the hotel.
    pub name: String,
    /// The name of its kind, the same in every hotel.
    pub class: String,
    /// What it costs, in credits.
    pub price: i32,
    /// What has happened to it.
    pub state: SaleState,
    /// The time it will be there.
    pub time_left: Duration,
}
