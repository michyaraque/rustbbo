pub mod answers;
pub mod belongings;
pub mod chat;
pub mod my_room;
mod navigator;
pub mod notices;
pub mod people;
pub mod pets;
mod quiz;
pub mod room;
mod social;
pub mod wired;

use std::borrow::Cow;

use framework::{FRAME_HEADER, Outbox};
use plugins::events::{Event, EventKind};
use proto::wire::Writer;

use crate::host::State;

/// How a packet or a message of the protocol is told to the plugins, and written again when one changes it.
pub struct Translation {
    pub name: &'static str,
    pub kind: EventKind,
    pub read: fn(&State, &[u8]) -> Option<Event>,
    pub write: fn(&[u8], &Event) -> Option<Vec<u8>>,
}

const RECEIVED: &[&[Translation]] = &[
    belongings::RECEIVED,
    chat::RECEIVED,
    navigator::RECEIVED,
    notices::RECEIVED,
    people::RECEIVED,
    quiz::RECEIVED,
    room::RECEIVED,
    social::RECEIVED,
];
const SENT: &[&[Translation]] = &[belongings::SENT, chat::SENT, navigator::SENT, people::SENT, room::SENT, social::SENT];

fn find(tables: &'static [&'static [Translation]], name: &str) -> Option<&'static Translation> {
    tables.iter().copied().flatten().find(|translation| translation.name == name)
}

pub fn received(name: &str) -> Option<&'static Translation> {
    find(RECEIVED, name)
}

pub fn sent(name: &str) -> Option<&'static Translation> {
    find(SENT, name)
}

impl Translation {
    /// What a plugin only knows, or can only stop: there is nothing to write.
    const fn told(name: &'static str, kind: EventKind, read: fn(&State, &[u8]) -> Option<Event>) -> Self {
        Self { name, kind, read, write: |_, _| None }
    }

    pub fn rewrite(&self, before: &Event, after: &Event, body: &mut Cow<[u8]>) {
        if before != after
            && !after.is_cancelled()
            && let Some(changed) = (self.write)(body, after)
        {
            *body = Cow::Owned(changed);
        }
    }
}

pub fn body_of(write: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut out = Outbox::default();
    out.send("", write);
    let mut body = Vec::new();
    out.drain(|_, frame| body = frame[FRAME_HEADER..].to_vec());
    body
}
