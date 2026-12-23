use plugins::api::Vote;
use plugins::events::{Event, EventKind, PollOffer, QuizAsked, QuizFinished, QuizVoted};
use proto::messages::{self, QuestionAnswered, QuestionFinished, QuizQuestion};
use proto::wire::Reader;

use super::Translation;
use crate::host::State;
use crate::modules::client_plugins::people::{count, user_with_id};

pub const RECEIVED: &[Translation] = &[
    Translation::told("Question", EventKind::QuizAsked, read_question),
    Translation::told("QuestionAnswered", EventKind::QuizVoted, read_vote),
    Translation::told("QuestionFinished", EventKind::QuizFinished, read_result),
    Translation::told("PollOffer", EventKind::PollOffered, read_poll),
];

fn read_question(_: &State, body: &[u8]) -> Option<Event> {
    let asked = QuizQuestion::parse(&mut Reader::new(body)).ok()?;
    Some(QuizAsked { question: asked.content, seconds: count(asked.duration_ms) / 1000 }.into())
}

fn read_vote(state: &State, body: &[u8]) -> Option<Event> {
    let QuestionAnswered { user_id, value, counts } = QuestionAnswered::parse(&mut Reader::new(body)).ok()?;
    let vote = if value == messages::Vote::DISLIKE { Vote::Dislike } else { Vote::Like };
    Some(QuizVoted { user: user_with_id(state, user_id)?, vote, likes: count(counts.likes), dislikes: count(counts.dislikes) }.into())
}

fn read_result(_: &State, body: &[u8]) -> Option<Event> {
    let counts = QuestionFinished::parse(&mut Reader::new(body)).ok()?.counts;
    Some(QuizFinished { likes: count(counts.likes), dislikes: count(counts.dislikes) }.into())
}

fn read_poll(_: &State, body: &[u8]) -> Option<Event> {
    let offer = messages::PollOffer::parse(&mut Reader::new(body)).ok()?;
    Some(PollOffer::new(offer.headline, offer.summary).into())
}
