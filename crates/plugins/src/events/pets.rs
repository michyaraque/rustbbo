use serde::{Deserialize, Serialize};

use crate::api::{PetOrder, Pets};

/// How a pet of the room is, as you asked with `pet.ask_care()`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PetCare {
    /// The number of the pet.
    pub id: i32,
    /// Its name.
    pub name: String,
    /// The account number of its owner.
    pub owner: i32,
    /// The name of its owner.
    pub owner_name: String,
    /// Its level.
    pub level: u32,
    /// The highest level it can have.
    pub most_level: u32,
    /// Its experience.
    pub experience: u32,
    /// The experience of its next level.
    pub next_level: u32,
    /// Its energy.
    pub energy: u32,
    /// The most energy it can have.
    pub most_energy: u32,
    /// How well fed it is.
    pub nutrition: u32,
    /// The best fed it can be.
    pub most_nutrition: u32,
    /// How many scratches it has received.
    pub scratches: u32,
    /// How many days old it is.
    pub days: u32,
}

impl PetCare {
    /// Scratches it. You can only do it some times each day.
    #[track_caller]
    pub fn scratch(&self) {
        Pets.scratch(self.id);
    }
}

/// The orders of a pet of the room, as you asked with `pet.ask_orders()`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PetOrders {
    /// The number of the pet.
    pub id: i32,
    /// The ones it already obeys.
    pub known: Vec<PetOrder>,
    /// The ones it will learn with more level.
    pub to_learn: Vec<PetOrder>,
}
