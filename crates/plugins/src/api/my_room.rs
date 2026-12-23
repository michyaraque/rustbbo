use serde::{Deserialize, Serialize};

use crate::api::Users;
use crate::rooms::Door;

choices! {
    /// Who may do something in a room.
    WhoCan {
        /// Only its owner.
        Owner,
        /// Those with rights.
        WithRights,
        /// Everybody.
        Everybody,
        /// The administrators of its group.
        GroupAdmins,
        /// The administrators of its group and those with rights.
        GroupAdminsAndRights,
    }
}

choices! {
    /// Who may trade in a room.
    Trading {
        /// Nobody.
        Nobody,
        /// Those with rights.
        WithRights,
        /// Everybody.
        Everybody,
    }
}

/// The settings of a room of yours. Change its fields and `settings.save()`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomSettings {
    /// The number of the room.
    pub room: i32,
    /// Its name.
    pub name: String,
    /// What it says about itself.
    pub description: String,
    /// Its tags, two at most.
    pub tags: Vec<String>,
    /// Who may enter.
    pub door: Door,
    /// A new password, for `Door::Password`. The one it has is never told.
    pub password: Option<String>,
    /// How many people fit. The hotel only takes some numbers: the nearest one is used.
    pub most_users: i32,
    /// Who may trade.
    pub trading: Trading,
    /// Whether others may bring their pets.
    pub allows_pets: bool,
    /// Whether the pets of others may eat the food of the room.
    pub allows_pets_to_eat: bool,
    /// Whether the pets are quiet.
    pub mutes_pets: bool,
    /// Whether a user can go through another one.
    pub allows_walking_through: bool,
    /// Whether the walls are hidden.
    pub hides_walls: bool,
    /// Who may mute users.
    pub who_can_mute: WhoCan,
    /// Who may kick users out.
    pub who_can_kick: WhoCan,
    /// Who may ban users.
    pub who_can_ban: WhoCan,
}

impl RoomSettings {
    /// Saves them in the room, as the button of its window does.
    #[track_caller]
    pub fn save(&self) {
        MyRoom.save(self);
    }
}

/// Somebody with rights in your room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RightsHolder {
    /// The number of their account.
    pub id: i32,
    /// Their name.
    pub name: String,
}

impl RightsHolder {
    /// Takes the rights away from them.
    #[track_caller]
    pub fn take_rights(&self) {
        Users.take_rights(self.id);
    }
}

/// Somebody who may not enter your room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BannedUser {
    /// The number of their account.
    pub id: i32,
    /// Their name.
    pub name: String,
}

impl BannedUser {
    /// Lets them enter again.
    #[track_caller]
    pub fn unban(&self) {
        MyRoom.unban(self.id);
    }
}

/// The room where you are, when it is yours. In the rooms of others nothing happens.
#[plugin_macros::calls(MyRoom)]
pub trait MyRoomHost {
    /// Asks the hotel for the settings of the room. They arrive at the event `room_settings`.
    #[needs(RoomSettings)]
    #[while_drawing]
    fn ask_settings(&mut self);

    /// Saves the settings that arrived at `room_settings`, with what you changed. `settings.save()` does the same.
    #[needs(RoomSettings)]
    fn save(&mut self, settings: &RoomSettings);

    /// Asks the hotel who has rights in the room. They arrive at the event `room_rights`.
    #[needs(Moderate)]
    #[while_drawing]
    fn ask_rights(&mut self);

    /// Takes the rights away from everybody.
    #[needs(Moderate)]
    fn take_all_rights(&mut self);

    /// Asks the hotel who is banned from the room. They arrive at the event `room_bans`.
    #[needs(Moderate)]
    #[while_drawing]
    fn ask_bans(&mut self);

    /// Lets somebody who is banned enter again. `user.unban()` does the same.
    #[needs(Moderate)]
    fn unban(&mut self, id: i32);
}
