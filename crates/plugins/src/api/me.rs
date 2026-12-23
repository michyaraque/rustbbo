use serde::{Deserialize, Serialize};

use crate::objects::{Dance, Effect, Look, Tile, User};

choices! {
    /// A gesture of your avatar.
    Expression {
        /// Waves the hand.
        Wave,
        /// Blows a kiss, for the club.
        Kiss,
        /// Laughs, for the club.
        Laugh,
        /// Falls asleep.
        Sleep,
        /// Jumps, for the club.
        Jump,
        /// Gives respect with the thumb.
        ThumbUp,
        /// The 67, for the club and only when the hotel has it on.
        SixSeven,
    }
}

impl Expression {
    /// Does it with your avatar.
    #[track_caller]
    pub fn show(self) {
        Me.express(self);
    }
}

choices! {
    /// A sign your avatar holds up.
    Sign {
        /// The number 0.
        Zero,
        /// The number 1.
        One,
        /// The number 2.
        Two,
        /// The number 3.
        Three,
        /// The number 4.
        Four,
        /// The number 5.
        Five,
        /// The number 6.
        Six,
        /// The number 7.
        Seven,
        /// The number 8.
        Eight,
        /// The number 9.
        Nine,
        /// The number 10.
        Ten,
        /// A heart.
        Heart,
        /// A skull.
        Skull,
        /// An exclamation mark.
        Exclamation,
        /// A football.
        Football,
        /// A smile.
        Smile,
        /// A red card.
        RedCard,
        /// A yellow card.
        YellowCard,
    }
}

impl Sign {
    /// Holds it up with your avatar.
    #[track_caller]
    pub fn show(self) {
        Me.hold_sign(self);
    }
}

choices! {
    /// How your avatar rests.
    Posture {
        /// Standing up.
        Stand,
        /// Sitting on the floor.
        Sit,
    }
}

choices! {
    /// The club you belong to.
    Club {
        /// None.
        None,
        /// The club.
        Club,
        /// The VIP club.
        Vip,
    }
}

starts_as!(Club::None);

choices! {
    /// What you may do in the room where you are.
    RoomRights {
        /// Nothing special.
        Visitor,
        /// You have rights.
        Rights,
        /// You are a member of its group and may decorate it.
        Member,
        /// You are an administrator of its group.
        Admin,
        /// It is yours.
        Owner,
        /// You are a moderator of the hotel.
        Moderator,
    }
}

starts_as!(RoomRights::Visitor);

/// What the client knows about you.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Myself {
    /// The number of your account.
    pub id: i32,
    /// Your name.
    pub name: String,
    /// Your motto.
    pub motto: String,
    /// How you look.
    pub look: Look,
    /// The club you belong to.
    pub club: Club,
    /// The respects you can still give today.
    pub respects_left: u32,
    /// The scratches you can still give to pets today.
    pub pet_respects_left: u32,
    /// What you may do in this room.
    pub rights: RoomRights,
    /// The number of the room you have as home.
    pub home_room: Option<i32>,
    /// The number of the room where you are.
    pub room: Option<i32>,
}

/// An effect of yours.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnEffect {
    /// Which one it is.
    pub effect: Effect,
    /// How many you have.
    pub amount: u32,
    /// The seconds left of the one that is open. It is none when it never ends.
    pub seconds_left: Option<u32>,
    /// Whether you have it on.
    pub is_on: bool,
}

/// Your avatar.
#[plugin_macros::calls(Me)]
pub trait MeHost {
    /// Walks to a tile of the room: `Me.walk((4, 7))`.
    #[needs(Walk)]
    fn walk(&mut self, tile: Tile);

    /// Turns to look at a tile. `user.look_at()` looks at somebody.
    #[needs(Walk)]
    fn look_at(&mut self, tile: Tile);

    /// Where you are, when you are in a room.
    fn tile(&mut self) -> Option<Tile>;

    /// Your avatar in the room.
    fn user(&mut self) -> Option<User>;

    /// What the client knows about you, in a room or not.
    fn about(&mut self) -> Option<Myself>;

    /// Changes your look: `Me.wear(&user.look)`. The hotel leaves out what you do not have.
    #[needs(Look)]
    fn wear(&mut self, look: &Look);

    /// Changes your motto.
    #[needs(Look)]
    fn change_motto(&mut self, motto: &str);

    /// Dances, or stops with `Dance::Stop`.
    #[needs(Look)]
    fn dance(&mut self, dance: Dance);

    /// Makes a gesture. `Expression::Wave.show()` does the same.
    #[needs(Look)]
    fn express(&mut self, expression: Expression);

    /// Holds up a sign. `Sign::Heart.show()` does the same.
    #[needs(Look)]
    fn hold_sign(&mut self, sign: Sign);

    /// Sits down or stands up.
    #[needs(Look)]
    fn rest(&mut self, posture: Posture);

    /// Makes a room your home, by its number.
    #[needs(Look)]
    fn change_home_room(&mut self, room: i32);

    /// Drops what you hold in the hand.
    #[needs(Look)]
    fn drop_hand_item(&mut self);

    /// Your effects.
    fn effects(&mut self) -> Vec<OwnEffect>;

    /// Puts one of your effects on, by its number, or takes off the one you have with `None`.
    #[needs(Look)]
    fn use_effect(&mut self, number: Option<u32>);
}
