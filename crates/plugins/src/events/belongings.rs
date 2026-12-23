use serde::{Deserialize, Serialize};

use crate::belongings::{Belongings, Currency, OwnedBadge, OwnedBot, OwnedFurni, OwnedPet, TradeState};

/// A part of the inventory has arrived.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventoryLoaded {
    /// Which one.
    pub part: Belongings,
}

/// A furni you did not have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FurniArrived {
    /// The new furni.
    pub furni: OwnedFurni,
}

/// A furni you no longer have in the inventory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FurniGone {
    /// The one you do not have any more.
    pub furni: OwnedFurni,
}

/// A pet you did not have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PetArrived {
    /// The new pet.
    pub pet: OwnedPet,
}

/// A bot you did not have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BotArrived {
    /// The new bot.
    pub bot: OwnedBot,
}

/// A currency has changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Payment {
    /// Which one.
    pub currency: Currency,
    /// What you had.
    pub before: i32,
    /// What you have now.
    pub now: i32,
}

impl Payment {
    /// What you have gained, or lost when it is less than zero.
    pub fn difference(&self) -> i32 {
        self.now.saturating_sub(self.before)
    }
}

/// You are about to ask somebody for a trade.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeAsked {
    /// The name of the other one.
    pub name: String,
}

/// A trade is about to open. If it is cancelled, it is closed for both.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeOpened {
    /// The name of the other one.
    pub name: String,
    /// Whether it was the other one who asked.
    pub was_asked_by_them: bool,
}

/// Somebody has added, removed or accepted something.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeChanged {
    /// How it is now.
    pub trade: TradeState,
}

/// A trade has ended well: these are the things that have changed hands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeCompleted {
    /// What each one has given.
    pub trade: TradeState,
}

/// A trade has been closed without exchanging anything.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeClosed {
    /// The name of the other one.
    pub name: String,
}

/// You have a new badge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BadgeArrived {
    /// The new badge.
    pub badge: OwnedBadge,
}
