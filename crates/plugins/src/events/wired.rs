use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::api::wired::value_named;
use crate::api::{WiredOwner, WiredValue, WiredVariable};

/// A value of the wired changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WiredValueChange {
    /// Whose it is.
    pub owner: WiredOwner,
    /// What it is worth now. It is none when it was taken away.
    pub now: Option<WiredValue>,
    /// What it was worth. It is none when it was not there.
    pub before: Option<WiredValue>,
}

impl WiredValueChange {
    /// The name of the variable.
    pub fn name(&self) -> &str {
        self.now.as_ref().or(self.before.as_ref()).map_or("", |value| &value.name)
    }
}

/// All the values of the room, a user or a furni, as an answer to `ask_values`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WiredValues {
    /// Whose they are.
    pub owner: WiredOwner,
    /// Each one of them.
    pub values: Vec<WiredValue>,
}

impl WiredValues {
    /// What a variable is worth, by its name.
    pub fn named(&self, name: &str) -> Option<i64> {
        value_named(&self.values, name)
    }
}

/// The variables of the room, as an answer to `Wired.ask_variables()`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WiredVariables {
    /// Each one of them.
    pub variables: Vec<WiredVariable>,
}

/// How much work the wired of the room are, and what it can have.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WiredLoad {
    /// The work they are now.
    pub cost: f64,
    /// The work they can be. Over it, the hotel leaves some undone.
    pub most_cost: f64,
    /// Whether the hotel says that the room is heavy.
    pub is_heavy: bool,
    /// The furni on the floor.
    pub furni: u32,
    /// How many there can be.
    pub most_furni: u32,
    /// The furni on the walls.
    pub wall_furni: u32,
    /// How many there can be.
    pub most_wall_furni: u32,
    /// The variables of furni that are kept when nobody is in the room.
    pub furni_variables: u32,
    /// How many there can be.
    pub most_furni_variables: u32,
    /// The variables of users that are kept.
    pub user_variables: u32,
    /// How many there can be.
    pub most_user_variables: u32,
    /// The variables of the room that are kept.
    pub room_variables: u32,
    /// How many there can be.
    pub most_room_variables: u32,
}

/// Something that has failed in the wired of the room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WiredError {
    /// What the hotel calls it.
    pub name: String,
    /// What kind of failure it is.
    pub category: String,
    /// How many times.
    pub times: u32,
    /// How long ago the last one was. Nothing when it has not happened.
    pub ago: Option<Duration>,
}

/// What has failed in the wired of the room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WiredErrors {
    /// Each kind of failure.
    pub errors: Vec<WiredError>,
}
