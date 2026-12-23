//! What is collected, and what you have of it.

use serde::{Deserialize, Serialize};

/// Something of a collection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Collectible {
    /// Its name, in the language of the hotel.
    pub name: String,
    /// The points it gives.
    pub score: u32,
    /// How many you have.
    pub amount: u32,
    /// How rare it is, as the hotel says it.
    pub rarity: String,
}

/// A collection and what you have of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Collection {
    /// Its name.
    pub name: String,
    /// Everything it has, what you do not have too.
    pub items: Vec<Collectible>,
    /// The points you have in it.
    pub score: u32,
    /// The points of the whole collection.
    pub total_score: u32,
    /// Whether it has a prize for you that you have not taken.
    pub has_prize: bool,
}

impl Collection {
    /// How many different things of it you have.
    pub fn collected(&self) -> usize {
        self.items.iter().filter(|item| item.amount > 0).count()
    }

    /// Whether you have all of it.
    pub fn is_complete(&self) -> bool {
        self.collected() == self.items.len()
    }

    /// What you do not have.
    pub fn missing(&self) -> impl Iterator<Item = &Collectible> {
        self.items.iter().filter(|item| item.amount == 0)
    }
}

/// How good a collector you are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CollectorScore {
    /// The points you have now.
    pub score: u32,
    /// The most points you have had.
    pub highest: u32,
    /// Your level.
    pub level: u32,
}
