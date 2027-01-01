use serde::{Deserialize, Serialize};

use crate::objects::{Tile, User};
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

choices! {
    /// What a box of the wired is.
    WiredKind {
        /// It says when the wired works.
        Trigger,
        /// It does something.
        Effect,
        /// The wired only goes on when it is so.
        Condition,
        /// It changes how the rest of the wired works.
        Addon,
        /// It chooses the furni or the users the wired works with.
        Selector,
        /// It makes a variable.
        Variable,
    }
}

/// How a box of the wired is set up, with the same fields as its window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WiredBox {
    /// Which one it is.
    pub furni: FurniId,
    /// What it is.
    pub kind: WiredKind,
    /// Its name, in the language of the hotel.
    pub name: String,
    /// Whether furni are chosen for it.
    pub picks_furni: bool,
    /// Whether it has a second list of furni.
    pub picks_twice: bool,
    /// How many furni each list takes.
    pub most_furni: u32,
    /// The furni that are chosen.
    pub picked: Vec<FurniId>,
    /// The ones of its second list.
    pub picked_second: Vec<FurniId>,
    /// The rest of its window, in the same order.
    pub fields: Vec<WiredField>,
}

impl WiredBox {
    /// The field with this title, in capitals or not.
    pub fn field(&self, title: &str) -> Option<&WiredField> {
        self.fields.iter().find(|field| field.title.to_lowercase() == title.to_lowercase())
    }
}

/// Something that is chosen or written in a box of the wired.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WiredField {
    /// What tells it from the others of the box, to change it. It is always the same in the boxes of a kind.
    pub number: u32,
    /// Its title, in the language of the hotel.
    pub title: String,
    /// What it has now and what it takes.
    pub value: WiredFieldValue,
}

/// What a field of a box of the wired has, and what it takes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WiredFieldValue {
    /// One of several options.
    Choice {
        /// All of them.
        options: Vec<String>,
        /// Which one is chosen, from 0.
        chosen: Option<u32>,
    },
    /// Boxes that are marked or not.
    Marks {
        /// Each one, with whether it is marked.
        options: Vec<(String, bool)>,
    },
    /// A number, as it is written in the window: seconds can have a half.
    Number {
        /// The one it has.
        text: String,
        /// The least it can be.
        least: String,
        /// The most it can be.
        most: String,
    },
    /// A text.
    Text {
        /// The one it has.
        text: String,
        /// How many letters it can have.
        longest: u32,
    },
    /// A variable of the wired, by its name.
    Variable {
        /// The one it has, or nothing.
        name: String,
        /// The ones it takes.
        options: Vec<String>,
    },
    /// A number or the name of a variable.
    NumberOrVariable {
        /// What it has.
        text: String,
        /// The variables it takes.
        options: Vec<String>,
    },
    /// A part of the floor of the room.
    Area {
        /// Two opposite corners. Nothing when none is chosen.
        corners: Option<(Tile, Tile)>,
    },
    /// Tiles around something, as it is drawn in the boxes that look around a furni or a user.
    Tiles {
        /// Each one, counted from it: `0,0` is where it is.
        tiles: Vec<Tile>,
        /// How far from it they can be.
        reach: u32,
    },
}

/// What changes in a box of the wired: `WiredChange::new().pick(&[lever]).choose(4, 1)`. What is not said stays as it was.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WiredChange {
    #[doc(hidden)]
    pub picked: Option<Vec<FurniId>>,
    #[doc(hidden)]
    pub picked_second: Option<Vec<FurniId>>,
    #[doc(hidden)]
    pub fields: Vec<(u32, WiredFieldChange)>,
}

#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WiredFieldChange {
    Choose(u32),
    Mark(u32, bool),
    Write(String),
    Area(Option<(Tile, Tile)>),
    Tiles(Vec<Tile>),
}

impl WiredChange {
    /// Nothing changes until something is added.
    pub fn new() -> Self {
        Self::default()
    }

    /// The furni that are chosen, in the place of those it had.
    pub fn pick<F: Into<FurniId> + Clone>(mut self, furni: &[F]) -> Self {
        self.picked = Some(furni.iter().cloned().map(Into::into).collect());
        self
    }

    /// The furni of its second list, in the place of those it had.
    pub fn pick_second<F: Into<FurniId> + Clone>(mut self, furni: &[F]) -> Self {
        self.picked_second = Some(furni.iter().cloned().map(Into::into).collect());
        self
    }

    /// Chooses an option of the field with this number, from 0.
    pub fn choose(mut self, field: u32, option: u32) -> Self {
        self.fields.push((field, WiredFieldChange::Choose(option)));
        self
    }

    /// Marks or unmarks a box of a field, from 0.
    pub fn mark(mut self, field: u32, option: u32, is_marked: bool) -> Self {
        self.fields.push((field, WiredFieldChange::Mark(option, is_marked)));
        self
    }

    /// Writes a number, a text or the name of a variable in a field.
    pub fn write(mut self, field: u32, text: impl ToString) -> Self {
        self.fields.push((field, WiredFieldChange::Write(text.to_string())));
        self
    }

    /// Gives a field its part of the floor, by two opposite corners, or none.
    pub fn area(mut self, field: u32, corners: Option<(Tile, Tile)>) -> Self {
        self.fields.push((field, WiredFieldChange::Area(corners)));
        self
    }

    /// Gives a field its tiles, counted from the furni or the user it looks around.
    pub fn tiles(mut self, field: u32, tiles: &[Tile]) -> Self {
        self.fields.push((field, WiredFieldChange::Tiles(tiles.to_vec())));
        self
    }
}

/// What came of reading or setting up a box of the wired.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WiredAnswer {
    /// Which box.
    pub furni: FurniId,
    /// How it is now. Nothing when it is not a box that can be set up.
    pub found: Option<WiredBox>,
    /// What the window of the box asks the player before saving something like this, such as that it is a lot of work for the room. It
    /// is saved all the same.
    pub warning: Option<String>,
    /// Why it could not be done, in the language of the hotel when the hotel says it.
    pub problem: Option<String>,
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

    /// Asks the hotel how a box of the wired is set up, without opening its window, where you may change the wired. It arrives at the event
    /// `wired_box`.
    #[while_drawing]
    fn ask_box(&mut self, furni: FurniId);

    /// Sets a box of the wired up, as its window does, and saves it. What came of it arrives at the event `wired_box`. You can ask for
    /// hundreds together: the client sends them little by little.
    #[needs(Wired)]
    fn set_up(&mut self, furni: FurniId, change: &WiredChange);

    /// What came of the last time a box was read or set up. Nothing while the hotel has not answered.
    fn box_of(&mut self, furni: FurniId) -> Option<WiredAnswer>;

    /// Asks the hotel how much work the wired of the room are and what its limits are, where you may see them. It arrives at the event
    /// `wired_load`.
    #[while_drawing]
    fn ask_load(&mut self);

    /// Asks the hotel what has failed in the wired of the room, where you may see them. It arrives at the event `wired_errors`.
    #[while_drawing]
    fn ask_errors(&mut self);
}

pub(crate) fn value_named(values: &[WiredValue], name: &str) -> Option<i64> {
    values.iter().find(|known| known.name == name).map(|known| known.value)
}

impl User {
    /// The values of the wired they have, among those the client knows.
    pub fn wired_values(&self) -> Vec<WiredValue> {
        Wired.values(self.into())
    }

    /// What one variable of the wired is worth for them, by its name, when the client knows it.
    pub fn wired_value(&self, name: &str) -> Option<i64> {
        value_named(&self.wired_values(), name)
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

    /// What one variable of the wired is worth for it, by its name, when the client knows it: `@state` is the state that the wired
    /// read and change, which is not always `furni.state`, the number of what it draws.
    pub fn wired_value(&self, name: &str) -> Option<i64> {
        value_named(&self.wired_values(), name)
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
