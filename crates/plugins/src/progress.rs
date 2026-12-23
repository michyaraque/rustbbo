//! What a player achieves.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::belongings::Price;

/// An achievement and how far you are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Achievement {
    /// Its number.
    pub id: i32,
    /// Its name, in the language of the hotel.
    pub name: String,
    /// The code of the badge of the level you are trying to get.
    pub badge: String,
    /// The code of its group.
    pub category: String,
    /// The level you are trying to get.
    pub level: i32,
    /// How many levels it has.
    pub levels: i32,
    /// What you have done of this level.
    pub done: i32,
    /// What this level needs.
    pub needed: i32,
    /// Whether you have its last level.
    pub is_finished: bool,
}

/// A quest and how far you are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quest {
    /// Its number.
    pub id: i32,
    /// Its name, in the language of the hotel.
    pub name: String,
    /// The code of the campaign it belongs to.
    pub campaign: String,
    /// What you have done.
    pub done: i32,
    /// What it needs.
    pub needed: i32,
    /// Whether it is the one you are doing.
    pub is_accepted: bool,
    /// What it gives.
    pub reward: Option<Price>,
    /// The time it has left, when it has an end.
    pub time_left: Option<Duration>,
}

choices! {
    /// How a daily task is.
    TaskState {
        /// There is something left to do.
        Active,
        /// It is done, and its prize is waiting.
        Completed,
        /// You already have its prize.
        Claimed,
    }
}

/// A daily task and how far you are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyTask {
    /// Its number.
    pub id: i64,
    /// Its code, the same in every hotel.
    pub code: String,
    /// What you have done.
    pub done: i32,
    /// What it needs.
    pub needed: i32,
    /// Whether it is done.
    pub state: TaskState,
    /// The time it has left.
    pub time_left: Duration,
}

/// A track of prizes and how far you are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RewardTrack {
    /// Its code, the same in every hotel.
    pub code: String,
    /// The points you have.
    pub points: i32,
    /// The points of its last prize.
    pub needed: i32,
    /// Whether you have its premium part.
    pub is_premium: bool,
    /// The prizes you can already take.
    pub prizes_ready: u32,
}

choices! {
    /// Where a prize comes from.
    PrizeSource {
        /// A door of the calendar.
        Calendar,
        /// The recycler.
        Recycler,
        /// Making something out of other furni.
        Crafting,
    }
}
