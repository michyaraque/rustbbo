use serde::{Deserialize, Serialize};

use crate::api::Mood;

/// The lights the dimmer of the room keeps, as you asked with `MoodLight.ask()`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moods {
    /// Whether it is on.
    pub is_on: bool,
    /// The place of the one that was chosen last.
    pub chosen: u32,
    /// The lights, in the order of their places.
    pub all: Vec<Mood>,
}
