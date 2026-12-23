use serde::{Deserialize, Serialize};

use crate::api::Users;
use crate::objects::{Look, Relationship};

/// A friend of yours.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Friend {
    /// The number of their account.
    pub id: i32,
    /// Their name.
    pub name: String,
    /// Their motto.
    pub motto: String,
    /// How they look.
    pub look: Look,
    /// Whether they are in the hotel now.
    pub is_online: bool,
    /// Whether you may go where they are.
    pub can_be_followed: bool,
    /// What they are to you, when you have said it.
    pub relationship: Option<Relationship>,
}

/// Somebody asks to be your friend.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FriendRequest {
    /// The number of their account.
    pub id: i32,
    /// Their name.
    pub name: String,
}

impl FriendRequest {
    /// Says yes.
    #[track_caller]
    pub fn accept(&self) {
        Friends.accept(self.id);
    }

    /// Says no.
    #[track_caller]
    pub fn decline(&self) {
        Friends.decline(self.id);
    }
}

/// Your friends.
#[plugin_macros::calls(Friends)]
pub trait FriendsHost {
    /// All of them, by name.
    #[needs(Friends)]
    fn all(&mut self) -> Vec<Friend>;

    /// Those who are in the hotel now, by name.
    #[needs(Friends)]
    fn online(&mut self) -> Vec<Friend>;

    /// The one with this name, in capitals or not.
    #[needs(Friends)]
    fn named(&mut self, name: &str) -> Option<Friend>;

    /// The one with this account number.
    #[needs(Friends)]
    fn with_id(&mut self, id: i32) -> Option<Friend>;

    /// Goes to the room where a friend is.
    #[needs(Friends)]
    fn follow(&mut self, id: i32);

    /// Says what a friend is to you, or forgets it with `None`.
    #[needs(Friends)]
    fn set_relationship(&mut self, id: i32, relationship: Option<Relationship>);

    /// Those who asked to be your friends and wait for an answer.
    #[needs(Friends)]
    fn requests(&mut self) -> Vec<FriendRequest>;

    /// Accepts somebody who asked to be your friend.
    #[needs(Friends)]
    fn accept(&mut self, id: i32);

    /// Says no to somebody who asked to be your friend.
    #[needs(Friends)]
    fn decline(&mut self, id: i32);

    /// Takes a friend out of your list.
    #[needs(Friends)]
    fn remove(&mut self, id: i32);

    /// Opens the conversation with a friend.
    fn open_chat(&mut self, id: i32);

    /// Sends a private message to a friend.
    #[needs(Messages)]
    fn send(&mut self, id: i32, text: &str);

    /// Invites some friends to the room where you are.
    #[needs(Messages)]
    fn invite(&mut self, ids: &[i32], text: &str);
}

impl Friend {
    /// Sends them a private message.
    #[track_caller]
    pub fn send(&self, text: impl ToString) {
        Friends.send(self.id, text);
    }

    /// Opens the conversation with them.
    #[track_caller]
    pub fn open_chat(&self) {
        Friends.open_chat(self.id);
    }

    /// Goes to the room where they are.
    #[track_caller]
    pub fn follow(&self) {
        Friends.follow(self.id);
    }

    /// Invites them to the room where you are.
    #[track_caller]
    pub fn invite(&self, text: impl ToString) {
        Friends.invite(&[self.id], text);
    }

    /// Says what they are to you, or forgets it with `None`.
    #[track_caller]
    pub fn set_relationship(&self, relationship: Option<Relationship>) {
        Friends.set_relationship(self.id, relationship);
    }

    /// Takes them out of your list.
    #[track_caller]
    pub fn remove(&self) {
        Friends.remove(self.id);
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
}
