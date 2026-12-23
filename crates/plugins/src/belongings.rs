//! What a player has and exchanges.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::api::{Inventory, Trade};
use crate::objects::Tile;
use crate::room::FurniClass;

choices! {
    /// A part of the inventory.
    Belongings {
        /// The furni.
        Furni,
        /// The badges.
        Badges,
        /// The bots.
        Bots,
        /// The pets.
        Pets,
    }
}

/// A furni of the inventory, as it was when you asked.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnedFurni {
    /// Its number, different for each one.
    pub id: i32,
    /// What it is.
    pub class: FurniClass,
    /// Whether it can be given in a trade.
    pub can_be_traded: bool,
    /// Whether it can be sold in the marketplace.
    pub can_be_sold: bool,
    /// Whether the recycler takes it.
    pub can_be_recycled: bool,
    /// The time it has left, when it is rented.
    pub expires_in: Option<Duration>,
}

impl OwnedFurni {
    /// Takes it with the pointer, to choose where it goes.
    #[track_caller]
    pub fn place(&self) {
        Inventory.place(self.id);
    }

    /// Puts it on a tile of the room. It is only for furni of the floor.
    #[track_caller]
    pub fn place_at(&self, tile: impl Into<Tile>) {
        Inventory.place_at(self.id, tile);
    }

    /// Adds it to the open trade.
    #[track_caller]
    pub fn offer(&self) {
        Trade.add(&[self.id]);
    }
}

/// A kind of furni of the inventory, with how many you have.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnedKind {
    /// What it is.
    pub class: FurniClass,
    /// How many of them you have.
    pub count: u32,
}

/// A badge of yours.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnedBadge {
    /// Its code, the same in every hotel.
    pub code: String,
    /// Its name, in the language of the hotel.
    pub name: String,
    /// What the hotel says about it.
    pub description: String,
    /// How many people have it, when the hotel says it.
    pub owners: Option<i32>,
    /// Whether it is one of those you are wearing.
    pub is_worn: bool,
}

/// A bot of the inventory.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnedBot {
    /// Its number.
    pub id: i32,
    /// The name it has now.
    pub name: String,
    /// Its motto.
    pub motto: String,
    /// The code of the parts and colours it wears.
    pub figure: String,
}

impl OwnedBot {
    /// Puts it on a tile of the room.
    #[track_caller]
    pub fn place_at(&self, tile: impl Into<Tile>) {
        Inventory.place_bot(self.id, tile);
    }
}

/// A pet of the inventory.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnedPet {
    /// Its number.
    pub id: i32,
    /// The name its owner gave it.
    pub name: String,
    /// Its level.
    pub level: i32,
    /// What animal it is, as the hotel calls it.
    pub kind: String,
}

impl OwnedPet {
    /// Puts it on a tile of the room.
    #[track_caller]
    pub fn place_at(&self, tile: impl Into<Tile>) {
        Inventory.place_pet(self.id, tile);
    }
}

/// Something that somebody offers in a trade.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradedFurni {
    /// Its number.
    pub id: i32,
    /// What it is.
    pub class: FurniClass,
}

/// What one of the two offers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeSide {
    /// The name of who offers it.
    pub name: String,
    /// The furni that are offered.
    pub furni: Vec<TradedFurni>,
    /// The credits its furni are worth, as the hotel says it.
    pub credits: i32,
    /// Whether they accept the trade as it is now.
    pub has_accepted: bool,
}

impl TradeSide {
    /// How many furni of a kind it has, by its class or its name.
    pub fn count(&self, kind: &str) -> usize {
        self.furni.iter().filter(|furni| furni.class.is_called(kind)).count()
    }
}

/// The trade that is open.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeState {
    /// What you offer.
    pub mine: TradeSide,
    /// What the other one offers.
    pub theirs: TradeSide,
    /// Both have accepted, and it only has to be confirmed.
    pub is_confirming: bool,
}

choices! {
    /// A kind of money.
    Currency {
        /// The credits.
        Credits,
        /// The duckets.
        Duckets,
        /// The diamonds.
        Diamonds,
        /// The silver of the collectibles.
        Silver,
        /// The emeralds of the collectibles.
        Emeralds,
        /// The first currency of the season, which changes with the hotel.
        SeasonalOne,
        /// The second currency of the season.
        SeasonalTwo,
        /// The third currency of the season.
        SeasonalThree,
        /// The fourth currency of the season.
        SeasonalFour,
        /// The fifth currency of the season.
        SeasonalFive,
    }
}

impl Currency {
    /// How much you have.
    pub fn amount(self) -> i32 {
        crate::api::Purse.amount(self)
    }
}

/// An amount of one currency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Price {
    /// How much.
    pub amount: i32,
    /// Of which currency.
    pub currency: Currency,
}
