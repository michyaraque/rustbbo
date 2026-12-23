use serde::{Deserialize, Serialize};

use crate::market::{MarketDay, MarketOffer, MarketSearch, Offer, Sale, SaleState, ShopPage};

/// The pages of the shop you asked for with `Shop.ask_pages()`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopPages {
    /// Every page, each one after the one that has it inside.
    pub pages: Vec<ShopPage>,
}

impl ShopPages {
    /// The pages with these words in their name, in capitals or not.
    pub fn named(&self, words: &str) -> Vec<&ShopPage> {
        let words = words.to_lowercase();
        self.pages.iter().filter(|page| page.name.to_lowercase().contains(&words)).collect()
    }
}

/// What a page of the shop sells, after `page.ask_offers()`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopOffers {
    /// The number of the page.
    pub page: i32,
    /// What it sells.
    pub offers: Vec<Offer>,
}

/// What the marketplace has, after `Market.ask(…)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketFound {
    /// What you looked for.
    pub search: MarketSearch,
    /// The furni it has found, each one with its cheapest offer.
    pub offers: Vec<MarketOffer>,
}

/// The prices of a furni in the marketplace, in credits, after `Market.ask_prices(…)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketPrices {
    /// Its name, in the language of the hotel.
    pub name: String,
    /// The name of its kind, the same in every hotel.
    pub class: String,
    /// What it has cost these last days.
    pub average: i32,
    /// The cheapest one now.
    pub lowest: i32,
    /// How many are for sale.
    pub offers: i32,
    /// The price of each day.
    pub days: Vec<MarketDay>,
}

/// What you sell or have sold, after `Market.ask_sales(…)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketSales {
    /// Which ones you asked for.
    pub state: SaleState,
    /// The credits that are waiting for you.
    pub credits: i32,
    /// Each thing you sell.
    pub offers: Vec<Sale>,
}
