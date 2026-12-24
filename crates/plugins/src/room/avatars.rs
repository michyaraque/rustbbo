use serde::{Deserialize, Serialize};

use crate::api::{Avatar, Camera, Me};
use crate::objects::{Effect, HandItem, Tile, User};
use crate::room::{Direction, Painted};

/// A bot of the room, as it was when you asked.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bot {
    /// Its place in the room, which changes every time it enters.
    pub index: i32,
    /// Its number.
    pub id: i32,
    /// Its name.
    pub name: String,
    /// Its motto.
    pub motto: String,
}

/// A pet of the room, as it was when you asked.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pet {
    /// Its place in the room, which changes every time it enters.
    pub index: i32,
    /// Its number.
    pub id: i32,
    /// Its name.
    pub name: String,
    /// The name of its owner.
    pub owner: String,
    /// Its level.
    pub level: i32,
}

/// Where an avatar is and where it looks.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    /// The tile where it is.
    pub tile: Tile,
    /// How high it is, in tiles.
    pub height: f32,
    /// Where its body looks.
    pub direction: Direction,
    /// What it is doing.
    pub pose: Pose,
}

/// What a user, a bot and a pet of the room have in common.
pub trait InRoom: Painted {
    #[doc(hidden)]
    fn place(&self) -> i32;

    /// Where it is now and where it looks. Nothing when it has left.
    fn spot(&self) -> Option<Spot> {
        Avatar.spot(self.place())
    }

    /// Clicks it once, like you would.
    fn click(&self) {
        Avatar.click(self.place());
    }

    /// Turns your avatar to look at it.
    fn look_at(&self) {
        if let Some(spot) = self.spot() {
            Me.look_at(spot.tile);
        }
    }

    /// Makes the camera go with it. `Camera.stop_following()` leaves it.
    fn follow(&self) {
        Camera.follow(self.place());
    }

    /// The tiles it would step on to get to one, from where its step ends when it is walking. It goes around the furni and the
    /// people, and is empty when there is no way. `Room.way(from, to)` is the one between two tiles.
    fn way_to(&self, tile: impl Into<Tile>) -> Vec<Tile> {
        Avatar.way_to(self.place(), tile)
    }

    /// Shows it walking over these tiles before the hotel says so. Only you see it. It goes two tiles ahead at most, follows the
    /// hotel when it takes another way, and goes back when a second passes without an answer.
    fn walk_ahead(&self, way: &[Tile]) {
        Avatar.walk_ahead(self.place(), way);
    }

    /// Gives it what you have in your hand. A bot does not take anything.
    fn give_hand_item(&self) {
        Avatar.give_hand_item(self.place());
    }
}

/// The place in the room of a user, a bot or a pet: `user.index`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Index(pub i32);

impl From<i32> for Index {
    fn from(index: i32) -> Self {
        Self(index)
    }
}

macro_rules! in_room {
    ($($kind:ty),*) => {
        $(impl From<&$kind> for Index {
            fn from(avatar: &$kind) -> Self {
                Self(avatar.index)
            }
        }

        impl InRoom for $kind {
            fn place(&self) -> i32 {
                self.index
            }
        })*
    };
}

in_room!(User, Bot, Pet);

choices! {
    /// What the body of an avatar does.
    Pose {
        /// Standing still.
        Stand,
        /// Walking.
        Walk,
        /// Sitting.
        Sit,
        /// Lying.
        Lie,
        /// Something else, such as swimming or what only a pet does.
        Other,
    }
}

/// Asks the client only the first time: a window draws a list again and again, and the names of the hotel do not change while it is
/// open. The pretend client is always asked, because each test has its own answers.
macro_rules! once {
    ($list:ty, $ask:expr) => {{
        #[cfg(target_family = "wasm")]
        {
            ::std::thread_local!(static LIST: ::std::cell::OnceCell<$list> = const { ::std::cell::OnceCell::new() });
            LIST.with(|list| list.get().filter(|list| !list.is_empty()).cloned().unwrap_or_else(|| {
                let found: $list = $ask;
                if !found.is_empty() {
                    let _ = list.set(found.clone());
                }
                found
            }))
        }
        #[cfg(not(target_family = "wasm"))]
        {
            $ask
        }
    }};
}

impl HandItem {
    /// The one with this name, in capitals or not.
    pub fn named(name: impl ToString) -> Option<Self> {
        let name = name.to_string();
        Self::all().into_iter().find(|item| item.name.to_lowercase() == name.to_lowercase())
    }

    /// The ones whose name has these words, in capitals or not.
    pub fn search(words: impl ToString) -> Vec<Self> {
        let words = words.to_string().to_lowercase();
        Self::all().into_iter().filter(|item| item.name.to_lowercase().contains(&words)).collect()
    }

    /// The one with this number.
    pub fn numbered(number: u32) -> Self {
        Self { number, name: String::new() }
    }

    /// Every one that has a name in this hotel.
    pub fn all() -> Vec<Self> {
        once!(Vec<HandItem>, Avatar.hand_items())
    }
}

impl Effect {
    /// The one with this name, in capitals or not.
    pub fn named(name: impl ToString) -> Option<Self> {
        let name = name.to_string();
        Self::all().into_iter().find(|effect| effect.name.to_lowercase() == name.to_lowercase())
    }

    /// The ones whose name has these words, in capitals or not.
    pub fn search(words: impl ToString) -> Vec<Self> {
        let words = words.to_string().to_lowercase();
        Self::all().into_iter().filter(|effect| effect.name.to_lowercase().contains(&words)).collect()
    }

    /// The one with this number.
    pub fn numbered(number: u32) -> Self {
        Self { number, name: String::new() }
    }

    /// Every one that has a name in this hotel.
    pub fn all() -> Vec<Self> {
        once!(Vec<Effect>, Avatar.effects())
    }

    /// Puts it on, when it is one of yours. `Me.use_effect(None)` takes it off. To see one you do not have, use
    /// `Things::Me.pretend_effect(&effect)`.
    #[track_caller]
    pub fn wear(&self) {
        Me.use_effect(Some(self.number));
    }
}
