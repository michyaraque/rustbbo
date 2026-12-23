//! What the navigator finds.

use serde::{Deserialize, Serialize};

use crate::api::Room;

choices! {
    /// A tab of the navigator.
    RoomList {
        /// The public rooms.
        Official,
        /// The rooms of everybody.
        Everyone,
        /// The rooms with an event.
        Events,
        /// Yours, your favourites, the last ones you visited and the ones of your friends.
        Mine,
    }
}

choices! {
    /// Where the navigator looks for the words.
    LookIn {
        /// Anywhere.
        Anything,
        /// The name of the room.
        Name,
        /// The name of its owner.
        Owner,
        /// Its tags.
        Tag,
        /// The name of its group.
        Group,
    }
}

choices! {
    /// Who can enter a room.
    Door {
        /// Everybody.
        Open,
        /// The ones the owner lets in.
        Doorbell,
        /// The ones who know the password.
        Password,
        /// The ones who can see it.
        Invisible,
        /// Some people, as the hotel decides.
        Limited,
    }
}

starts_as!(Door::Open);

/// A room of the navigator.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoundRoom {
    /// Its number.
    pub id: i32,
    /// Its name.
    pub name: String,
    /// What its owner says about it.
    pub description: String,
    /// The name of its owner.
    pub owner: String,
    /// How many people are inside.
    pub users: i32,
    /// How many people fit.
    pub most_users: i32,
    /// The likes it has.
    pub score: i32,
    /// Its tags.
    pub tags: Vec<String>,
    /// Who can enter.
    pub door: Door,
    /// The name of its group.
    pub group: Option<String>,
}

impl FoundRoom {
    /// Goes to it.
    #[track_caller]
    pub fn enter(&self) {
        Room.go(self.id);
    }
}

/// Some rooms under the same title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoundList {
    /// The name the hotel gives to the list, always the same: `popular`.
    pub code: String,
    /// The title, when it is not one of the usual ones.
    pub title: String,
    /// The rooms, in the order they are shown.
    pub rooms: Vec<FoundRoom>,
}
