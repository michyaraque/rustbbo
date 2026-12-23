use serde::{Deserialize, Serialize};

use crate::api::Friends;

/// A private message.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrivateMessage {
    /// The number of the conversation: the account of the friend, or a group when it is less than 0.
    pub chat: i32,
    /// The account number of who writes it.
    pub from: i32,
    /// The name of who writes it.
    pub name: String,
    /// What it says. You can change it.
    pub text: String,
}

impl PrivateMessage {
    /// Whether it is of the chat of a group.
    pub fn is_group(&self) -> bool {
        self.chat < 0
    }

    /// Answers in the same conversation.
    #[track_caller]
    pub fn answer(&self, text: impl ToString) {
        Friends.send(self.chat, text);
    }
}

/// A friend invites you to the room where they are.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invitation {
    /// The account number of the friend.
    pub id: i32,
    /// Their name.
    pub name: String,
    /// What they say. You can change it.
    pub text: String,
}
