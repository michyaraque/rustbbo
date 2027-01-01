//! Who makes a method run when its time comes, the same in the client and in the pretend one of the tests.

use crate::api::{Again, Call};
use crate::permission::Permission;

/// The first `ADDITIONS` whose plugins have to say that they repeat things in the name of the player.
pub const SINCE: u32 = 7;

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rhythm {
    /// It runs one time, for something that has just happened.
    Once,
    /// It goes on by itself.
    Repeated,
    /// It goes on by itself, with the permission for it.
    Automated,
    Asked,
}

impl Rhythm {
    /// The one of a timer that begins now, in the middle of another one or not. One that begins the next goes on by itself too.
    pub fn of(now: Option<Self>, again: Again) -> Self {
        match (now, again) {
            (Some(Self::Automated), _) => Self::Automated,
            (None, Again::Once) => Self::Once,
            _ => Self::Repeated,
        }
    }

    pub fn allows(self, call: &Call) -> bool {
        !matches!(self, Self::Repeated | Self::Asked) || call.is_read() || is_only_seen(call) || !call.permission().is_some_and(acts)
    }
}

fn is_only_seen(call: &Call) -> bool {
    matches!(call, Call::FriendBar(_))
}

fn acts(permission: Permission) -> bool {
    use Permission::{
        Click, Friends, Furni, Groups, Interact, Look, Messages, Moderate, Packets, Quests, RoomSettings, Speak, Trade, Travel,
        UseInventory, Walk, Wired,
    };
    matches!(
        permission,
        Click
            | Friends
            | Furni
            | Groups
            | Interact
            | Look
            | Messages
            | Moderate
            | Packets
            | Quests
            | RoomSettings
            | Speak
            | Trade
            | Travel
            | UseInventory
            | Walk
            | Wired
    )
}

/// What an author reads when it is left out.
pub fn explained(call: &Call, rhythm: Rhythm) -> String {
    let call = call.written();
    if rhythm == Rhythm::Asked {
        return format!("`{call}` is done by the AI alone, and the player has to allow it: use `Ai.automate(…)` in the place of `ask`");
    }
    format!(
        "`{call}` goes on by itself, and the player has to allow it: begin it with `timer.automate(…)` in the place of `every`, \
         `after` or `#[every]`"
    )
}
