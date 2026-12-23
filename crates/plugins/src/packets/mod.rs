//! The messages between the client and the hotel, for what the rest of the API does not reach.

macro_rules! messages {
    ($(#[doc = $about:literal])* $name:ident { $($(#[doc = $help:literal])+ $choice:ident),* $(,)? }) => {
        $(#[doc = $about])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[non_exhaustive]
        #[repr(u16)]
        pub enum $name {
            $($(#[doc = $help])+ $choice),*
        }

        listed!($name, [$($about),*], $($choice [$($help),+]),*);

        impl $name {
            /// Every one of them.
            pub const ALL: &'static [Self] = &[$(Self::$choice),*];

            /// How it is written after the name of the enum.
            pub fn name(self) -> &'static str {
                match self { $(Self::$choice => stringify!($choice)),* }
            }
        }

        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str(self.name())
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                if serializer.is_human_readable() { self.name().serialize(serializer) } else { (*self as u16).serialize(serializer) }
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let known = if deserializer.is_human_readable() {
                    let name = String::deserialize(deserializer)?;
                    Self::ALL.iter().find(|known| known.name() == name)
                } else {
                    Self::ALL.get(usize::from(u16::deserialize(deserializer)?))
                };
                known.copied().ok_or_else(|| serde::de::Error::custom("an unknown message"))
            }
        }
    };
}

mod fields;
mod fixed;
mod incoming;
mod outgoing;
pub mod refused;

use serde::{Deserialize, Serialize};

pub use self::fields::{Fields, Read, Write};
pub use self::incoming::Incoming;
pub use self::outgoing::Outgoing;
use crate::api::Packets;

/// A message, in one direction or the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PacketName {
    /// It arrives from the hotel.
    In(Incoming),
    /// The client sends it.
    Out(Outgoing),
}

impl PacketName {
    /// Its name in the lists.
    pub fn name(self) -> &'static str {
        match self {
            Self::In(name) => name.name(),
            Self::Out(name) => name.name(),
        }
    }

    /// Whether a plugin can only see it or stop it.
    pub fn is_fixed(self) -> bool {
        match self {
            Self::In(name) => name.is_fixed(),
            Self::Out(name) => name.is_fixed(),
        }
    }
}

impl From<Incoming> for PacketName {
    fn from(name: Incoming) -> Self {
        Self::In(name)
    }
}

impl From<Outgoing> for PacketName {
    fn from(name: Outgoing) -> Self {
        Self::Out(name)
    }
}

impl Incoming {
    /// The client stops hearing it while the plugin runs.
    #[track_caller]
    pub fn block(self) {
        Packets.block(self.into());
    }

    /// The client hears it again.
    #[track_caller]
    pub fn unblock(self) {
        Packets.unblock(self.into());
    }
}

impl Outgoing {
    /// Sends it with its fields: `Outgoing::LookTo.send((4, 7))`.
    #[track_caller]
    pub fn send(self, fields: impl Write) {
        Packets.send(self, &fields::bytes_of(&fields));
    }

    /// The client stops sending it while the plugin runs.
    #[track_caller]
    pub fn block(self) {
        Packets.block(self.into());
    }

    /// The client sends it again.
    #[track_caller]
    pub fn unblock(self) {
        Packets.unblock(self.into());
    }
}
