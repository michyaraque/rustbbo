use serde::{Deserialize, Serialize};

use crate::api::{Room, Vote};
use crate::objects::User;

/// Somebody asks the whole room a question, which is answered with a thumb up or down.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuizAsked {
    /// The question.
    pub question: String,
    /// How many seconds there are to answer.
    pub seconds: u32,
}

impl QuizAsked {
    /// Answers it, once.
    #[track_caller]
    pub fn vote(&self, vote: Vote) {
        Room.vote(vote);
    }
}

/// Somebody has answered the question of the room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuizVoted {
    /// Who.
    pub user: User,
    /// What they answered.
    pub vote: Vote,
    /// How many like it until now.
    pub likes: u32,
    /// How many do not.
    pub dislikes: u32,
}

/// The question of the room is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuizFinished {
    /// How many like it.
    pub likes: u32,
    /// How many do not.
    pub dislikes: u32,
}

/// The hotel is about to ask whether you want to answer a poll.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PollOffer {
    /// Its title.
    pub title: String,
    /// What it is about.
    pub summary: String,
}
