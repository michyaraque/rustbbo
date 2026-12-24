use crate::objects::Tile;
use crate::room::{Bot, Pet, RoomInfo};

choices! {
    /// The answer to a question of the room.
    Vote {
        /// A thumb down.
        Dislike,
        /// A thumb up.
        Like,
    }
}

/// The room where you are.
#[plugin_macros::calls(Room)]
pub trait RoomHost {
    /// Its name, owner, size and what you can do in it. Nothing when you are not in a room.
    fn info(&mut self) -> Option<RoomInfo>;

    /// Goes to a room by its number.
    #[needs(Travel)]
    fn go(&mut self, id: i32);

    /// Goes to your home room.
    #[needs(Travel)]
    fn go_home(&mut self);

    /// Leaves the room, to the view of the hotel.
    #[needs(Travel)]
    fn leave(&mut self);

    /// Leaves the room and enters it again.
    #[needs(Travel)]
    fn reload(&mut self);

    /// Lets somebody who rang at the door in, where you may. `bell.let_in()` does the same.
    #[needs(Moderate)]
    fn let_in(&mut self, name: &str);

    /// Does not let somebody who rang at the door in. `bell.refuse()` does the same.
    #[needs(Moderate)]
    fn refuse(&mut self, name: &str);

    /// How high a tile is with what is on it. Nothing where there is no floor.
    fn height(&mut self, tile: Tile) -> Option<f32>;

    /// Every tile where there is floor.
    fn tiles(&mut self) -> Vec<Tile>;

    /// The bots of the room.
    fn bots(&mut self) -> Vec<Bot>;

    /// The pets of the room.
    fn pets(&mut self) -> Vec<Pet>;

    /// Whether you can still like the room: once for each one, and never yours.
    fn can_like(&mut self) -> bool;

    /// Likes the room, as the thumb of its tools does.
    #[needs(Interact)]
    fn like(&mut self);

    /// Answers the question that is open in the room. `question.vote(Vote::Like)` does the same.
    #[needs(Interact)]
    fn vote(&mut self, vote: Vote);

    /// The tiles somebody would step on to go from one to another, with the last one and without the first. It goes around the
    /// furni and the people, and is empty when there is no way.
    fn way(&mut self, from: Tile, to: Tile) -> Vec<Tile>;

    /// How high the floor of a tile is, without what is on it. Nothing where there is no floor.
    fn floor_height(&mut self, tile: Tile) -> Option<f32>;
}

impl Room {
    /// Whether the room where you are is yours: `if Room.is_mine() { … }`.
    pub fn is_mine(&self) -> bool {
        self.info().is_some_and(|room| room.is_mine())
    }

    /// Whether you can move the furni of the room where you are.
    pub fn can_build(&self) -> bool {
        self.info().is_some_and(|room| room.can_build())
    }
}
