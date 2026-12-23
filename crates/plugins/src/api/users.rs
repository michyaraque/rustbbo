use crate::api::{Friends, Me};
use crate::objects::{Relationship, User};

choices! {
    /// How long a user stays out of a room.
    BanTime {
        /// One hour.
        Hour,
        /// One day.
        Day,
        /// Until the owner forgives them.
        Forever,
    }
}

/// The users of the room and their profiles.
#[plugin_macros::calls(Users)]
pub trait UsersHost {
    /// Everybody in the room, you included.
    #[needs(Users)]
    fn all(&mut self) -> Vec<User>;

    /// The one with this name, in capitals or not.
    #[needs(Users)]
    fn named(&mut self, name: &str) -> Option<User>;

    /// The one with this account number.
    #[needs(Users)]
    fn with_id(&mut self, id: i32) -> Option<User>;

    /// The one that is selected.
    #[needs(Users)]
    fn selected(&mut self) -> Option<User>;

    /// Asks the hotel for a profile without opening it. It arrives later at the event `profile`.
    #[needs(Users)]
    #[while_drawing]
    fn ask_profile(&mut self, id: i32);

    /// Asks the hotel for the badges somebody wears. They arrive later at the event `badges`.
    #[needs(Users)]
    #[while_drawing]
    fn ask_badges(&mut self, id: i32);

    /// Opens the window of a profile.
    fn open_profile(&mut self, id: i32);

    /// Gives one of your respects of today.
    #[needs(Interact)]
    fn respect(&mut self, id: i32);

    /// Asks to trade with the one with this place in the room.
    #[needs(Interact)]
    fn trade(&mut self, index: i32);

    /// Asks somebody to be your friend.
    #[needs(Interact)]
    fn ask_as_friend(&mut self, id: i32, name: &str);

    /// Stops seeing what somebody says.
    #[needs(Interact)]
    fn ignore(&mut self, id: i32);

    /// Sees again what somebody says.
    #[needs(Interact)]
    fn stop_ignoring(&mut self, id: i32);

    /// Kicks somebody out of the room, where you may.
    #[needs(Moderate)]
    fn kick(&mut self, id: i32);

    /// Mutes somebody for some minutes, where you may.
    #[needs(Moderate)]
    fn mute(&mut self, id: i32, minutes: u32);

    /// Bans somebody from the room, where you may.
    #[needs(Moderate)]
    fn ban(&mut self, id: i32, time: BanTime);

    /// Gives somebody rights in your room.
    #[needs(Moderate)]
    fn give_rights(&mut self, id: i32);

    /// Takes the rights of somebody in your room away.
    #[needs(Moderate)]
    fn take_rights(&mut self, id: i32);
}

impl User {
    /// Whispers to them.
    #[track_caller]
    pub fn whisper(&self, text: impl ToString) {
        crate::api::Chat.whisper(&self.name, text);
    }

    /// Gives them one of your respects of today.
    #[track_caller]
    pub fn respect(&self) {
        Users.respect(self.id);
    }

    /// Asks them to trade.
    #[track_caller]
    pub fn trade(&self) {
        Users.trade(self.index);
    }

    /// Asks them to be your friend.
    #[track_caller]
    pub fn ask_as_friend(&self) {
        Users.ask_as_friend(self.id, &self.name);
    }

    /// Says what they are to you, when they are your friend. `None` forgets it.
    #[track_caller]
    pub fn set_relationship(&self, relationship: Option<Relationship>) {
        Friends.set_relationship(self.id, relationship);
    }

    /// Stops seeing what they say.
    #[track_caller]
    pub fn ignore(&self) {
        Users.ignore(self.id);
    }

    /// Sees again what they say.
    #[track_caller]
    pub fn stop_ignoring(&self) {
        Users.stop_ignoring(self.id);
    }

    /// Opens their profile.
    #[track_caller]
    pub fn open_profile(&self) {
        Users.open_profile(self.id);
    }

    /// Asks the hotel for their profile. It arrives later at the event `profile`.
    #[track_caller]
    pub fn ask_profile(&self) {
        Users.ask_profile(self.id);
    }

    /// Asks the hotel for the badges they wear. They arrive later at the event `badges`.
    #[track_caller]
    pub fn ask_badges(&self) {
        Users.ask_badges(self.id);
    }

    /// Dresses you like them.
    #[track_caller]
    pub fn copy_look(&self) {
        Me.wear(&self.look);
    }

    /// Kicks them out of the room, where you may.
    #[track_caller]
    pub fn kick(&self) {
        Users.kick(self.id);
    }

    /// Mutes them for some minutes, where you may.
    #[track_caller]
    pub fn mute(&self, minutes: u32) {
        Users.mute(self.id, minutes);
    }

    /// Bans them from the room, where you may.
    #[track_caller]
    pub fn ban(&self, time: BanTime) {
        Users.ban(self.id, time);
    }

    /// Gives them rights in your room.
    #[track_caller]
    pub fn give_rights(&self) {
        Users.give_rights(self.id);
    }

    /// Takes their rights in your room away.
    #[track_caller]
    pub fn take_rights(&self) {
        Users.take_rights(self.id);
    }
}
