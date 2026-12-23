use serde::{Deserialize, Serialize};

use crate::api::{Expression, GroupEntry, Room, Sign};
use crate::objects::{Dance, Effect, HandItem, Look, User};

/// Somebody of the room changed their look, their motto or their points.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserChange {
    /// How they are now.
    pub user: User,
    /// How they were.
    pub before: User,
}

impl UserChange {
    /// Whether the look is another one.
    pub fn is_look(&self) -> bool {
        self.user.look != self.before.look
    }

    /// Whether the motto is another one.
    pub fn is_motto(&self) -> bool {
        self.user.motto != self.before.motto
    }
}

/// Somebody of the room has another name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Renamed {
    /// Who, with the new name.
    pub user: User,
    /// The name they had.
    pub before: String,
}

/// Somebody of the room started to dance, or stopped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Danced {
    /// Who.
    pub user: User,
    /// What they dance now, or `Dance::Stop`.
    pub dance: Dance,
}

/// Somebody of the room started to write, or stopped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserTyping {
    /// Who.
    pub user: User,
    /// Whether they are writing now.
    pub is_typing: bool,
}

/// Somebody of the room fell asleep, or came back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserAway {
    /// Who.
    pub user: User,
    /// Whether they are asleep now.
    pub is_away: bool,
}

/// Somebody of the room has something else in the hand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandItemChange {
    /// Who.
    pub user: User,
    /// What they hold now, or nothing.
    pub item: Option<HandItem>,
}

/// Somebody of the room makes a gesture.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Expressed {
    /// Who.
    pub user: User,
    /// The gesture.
    pub expression: Expression,
}

/// Somebody of the room holds a sign up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Signed {
    /// Who.
    pub user: User,
    /// The sign.
    pub sign: Sign,
}

/// Somebody of the room has another effect on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectChange {
    /// Who.
    pub user: User,
    /// The effect they have on now, or nothing.
    pub effect: Option<Effect>,
}

/// Somebody rings at the door of the room and waits. Cancel it and the client does not show them in its list.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Doorbell {
    /// The name of who rings.
    pub name: String,
}

impl Doorbell {
    /// Lets them in.
    #[track_caller]
    pub fn let_in(&self) {
        Room.let_in(&self.name);
    }

    /// Does not let them in.
    #[track_caller]
    pub fn refuse(&self) {
        Room.refuse(&self.name);
    }
}

/// Somebody of the room received respect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Respected {
    /// Who received it.
    pub user: User,
    /// How many they have received in their life.
    pub total: u32,
}

/// The badges somebody wears.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Badges {
    /// The number of their account.
    pub id: i32,
    /// The codes of the badges, in order.
    pub badges: Vec<String>,
}

/// The profile of a user, as an answer to `ask_profile`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Profile {
    /// The number of their account.
    pub id: i32,
    /// Their name.
    pub name: String,
    /// Their motto.
    pub motto: String,
    /// The code of their look.
    pub figure: String,
    /// The day they came to the hotel, as the hotel writes it.
    pub created: String,
    /// The points of their achievements.
    pub achievement_points: u32,
    /// How many friends they have.
    pub friends: u32,
    /// Whether they are a friend of yours.
    pub is_friend: bool,
    /// Whether you have asked them to be friends.
    pub is_asked: bool,
    /// Whether they are in the hotel. It is none when they hide it.
    pub is_online: Option<bool>,
    /// The seconds since they were here, when they show it.
    pub seconds_away: Option<u32>,
    /// Their groups.
    pub groups: Vec<GroupEntry>,
    /// Their level.
    pub level: u32,
    /// Their star gems.
    pub star_gems: u32,
    /// How many badges they have.
    pub badges: u32,
    /// Whether they hide their profile.
    pub is_hidden: bool,
}

/// You are about to change your look.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wear {
    /// The look you put on. You can change it.
    pub look: Look,
}
