use serde::de::{DeserializeOwned, Error};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::{Event, EventKind, Steps};
use crate::wire;

/// An event as it travels: a plugin only opens the kinds it listens to, so it does not carry the code of the others.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Packed {
    kind: EventKind,
    #[serde(with = "serde_bytes")]
    message: Vec<u8>,
    /// Whether somebody of this plugin has cancelled it.
    #[serde(skip)]
    is_cancelled: bool,
}

/// An event, open or packed.
#[doc(hidden)]
pub trait Happening: Serialize {
    fn kind(&self) -> EventKind;
}

impl Happening for Event {
    fn kind(&self) -> EventKind {
        self.kind()
    }
}

impl Happening for Packed {
    fn kind(&self) -> EventKind {
        self.kind
    }
}

/// What happened, as it travels to a plugin.
#[doc(hidden)]
pub trait Message: Serialize + DeserializeOwned {
    /// What is written, which is the message itself unless several of them travel together.
    type Carried: DeserializeOwned;

    fn is_stopped(&self) -> bool {
        false
    }

    fn pack(&self) -> Vec<u8> {
        wire::encode(self)
    }

    /// Goes over those that came. Nothing is heard when they are not understood.
    fn each(bytes: &[u8], mut hear: impl FnMut(&mut Self)) {
        if let Some(mut message) = wire::decode(bytes) {
            hear(&mut message);
        }
    }
}

impl Packed {
    pub(crate) fn new<M: Message>(kind: EventKind, message: &M) -> Self {
        Self { kind, message: message.pack(), is_cancelled: false }
    }

    /// Several steps in one message.
    pub fn steps(steps: &Steps) -> Self {
        Self { kind: EventKind::UserMoved, message: wire::encode(steps), is_cancelled: false }
    }

    pub fn kind(&self) -> EventKind {
        self.kind
    }

    /// Whether it does not happen any more, so whoever comes next does not hear of it.
    pub fn is_cancelled(&self) -> bool {
        self.is_cancelled
    }

    pub(crate) fn read<M: Message + Clone>(&self) -> Option<M> {
        let mut read = None;
        M::each(&self.message, |message| read = Some(message.clone()));
        read
    }

    pub fn pass<M: Message>(&mut self, mut hear: impl FnMut(&mut M)) {
        let mut changed = None;
        M::each(&self.message, |message| {
            hear(message);
            changed = self.kind.can_be_changed().then(|| (message.pack(), message.is_stopped()));
        });
        if let Some((changed, is_cancelled)) = changed {
            (self.message, self.is_cancelled) = (changed, is_cancelled);
        }
    }
}

impl Serialize for Event {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.pack().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Event {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let packed = Packed::deserialize(deserializer)?;
        Self::unpack(&packed).ok_or_else(|| D::Error::custom("the event is not understood"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::Walk;

    #[test]
    fn an_event_with_something_newer_goes_on_as_it_came() {
        let newer = Packed { kind: EventKind::Walk, message: vec![0xff], is_cancelled: false };
        let mut passed = newer.clone();
        passed.pass(|_: &mut Walk| panic!("it cannot be read"));
        assert_eq!(passed, newer);
    }
}
