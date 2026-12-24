use serde::{Deserialize, Serialize};

use crate::objects::User;
use crate::room::{Furni, FurniId};

choices! {
    /// What has a variable of the wired.
    Holder {
        /// Each furni has its own value.
        Furni,
        /// Each user has their own value.
        User,
        /// The room has one value.
        Room,
        /// It only exists while a wired runs.
        Run,
    }
}

/// A variable of the wired of the room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WiredVariable {
    /// Its name.
    pub name: String,
    /// What has it.
    pub holder: Holder,
    /// Whether it has a number, or is only there or not.
    pub has_value: bool,
}

/// A value written in a furni.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FurniValue {
    /// Its name.
    pub name: String,
    /// What it is worth.
    pub value: String,
}

/// Whose value it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum WiredOwner {
    /// The room.
    Room,
    /// A user, by their place in the room: `user.index`.
    User(i32),
    /// A furni.
    Furni(FurniId),
}

impl From<&User> for WiredOwner {
    fn from(user: &User) -> Self {
        Self::User(user.index)
    }
}

impl From<&Furni> for WiredOwner {
    fn from(furni: &Furni) -> Self {
        Self::Furni(furni.id)
    }
}

/// What a variable of the wired is worth for the room, a user or a furni.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WiredValue {
    /// The name of the variable. It is empty until the client knows the variables: `Wired.ask_variables()`.
    pub name: String,
    /// Its number, or 0 when the variable is only there or not.
    pub value: i64,
    /// The text the room gives to that number, when it has one.
    pub text: Option<String>,
}

/// The wired of the room.
#[plugin_macros::calls(Wired)]
pub trait WiredHost {
    /// Opens the menu of the wired, or closes it.
    fn toggle_menu(&mut self);

    /// Whether the room has a wired that waits for clicks on users.
    fn waits_for_clicks(&mut self) -> bool;

    /// The variables of the room. Only the ones the client has already asked for, such as when its menu is opened.
    fn variables(&mut self) -> Vec<WiredVariable>;

    /// The values written in a furni that the client shows about it.
    fn furni_values(&mut self, id: FurniId) -> Vec<FurniValue>;

    /// The values of the room, a user or a furni that the client knows: those it shows over them and those that were
    /// asked for. `user.wired_values()` and `furni.wired_values()` do the same.
    fn values(&mut self, owner: WiredOwner) -> Vec<WiredValue>;

    /// Asks the hotel for the variables of the room, where you may see its wired. They arrive at the event
    /// `wired_variables`.
    #[while_drawing]
    fn ask_variables(&mut self);

    /// Asks the hotel for all the values of the room, a user or a furni, where you may see its wired. They arrive at the
    /// event `wired_values`.
    #[while_drawing]
    fn ask_values(&mut self, owner: WiredOwner);

    /// Whether you may change the wired of the room.
    fn can_edit(&mut self) -> bool;

    /// Changes what a variable is worth for the room, a user or a furni, where you may change the wired: one of the room, or one
    /// of the hotel, such as the altitude of a furni. The variable is said by its name, once the client knows the variables
    /// (`Wired.ask_variables()`), or by its number. `user.set_wired_value(…)` and `furni.set_wired_value(…)` do the same.
    #[needs(Wired)]
    fn set_value(&mut self, owner: WiredOwner, variable: &str, value: i32);
}

impl User {
    /// The values of the wired they have, among those the client knows.
    pub fn wired_values(&self) -> Vec<WiredValue> {
        Wired.values(self.into())
    }

    /// Asks the hotel for the values of the wired they have. They arrive at the event `wired_values`.
    #[track_caller]
    pub fn ask_wired_values(&self) {
        Wired.ask_values(self.into());
    }

    /// Changes one of the values of the wired it has: `Wired.set_value` tells more.
    #[track_caller]
    pub fn set_wired_value(&self, variable: impl ToString, value: i32) {
        Wired.set_value(self.into(), variable, value);
    }
}

impl Furni {
    /// The values of the wired it has, among those the client knows.
    pub fn wired_values(&self) -> Vec<WiredValue> {
        Wired.values(self.into())
    }

    /// Asks the hotel for the values of the wired it has. They arrive at the event `wired_values`.
    #[track_caller]
    pub fn ask_wired_values(&self) {
        Wired.ask_values(self.into());
    }

    /// Changes one of the values of the wired it has: `Wired.set_value` tells more.
    #[track_caller]
    pub fn set_wired_value(&self, variable: impl ToString, value: i32) {
        Wired.set_value(self.into(), variable, value);
    }
}
