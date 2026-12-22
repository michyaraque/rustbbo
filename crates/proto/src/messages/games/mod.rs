macro_rules! int_record {
    ($name:ident { $($field:ident),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
        pub struct $name {
            $(pub $field: i32,)+
        }

        impl $name {
            pub fn parse(r: &mut crate::wire::Reader) -> crate::wire::WireResult<Self> {
                Ok(Self { $($field: r.int()?,)+ })
            }

            pub fn write(&self, w: &mut crate::wire::Writer) {
                $(w.int(self.$field);)+
            }
        }
    };
}

macro_rules! int_message {
    ($name:ident($($field:ident),*) = $wire:literal) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct $name {
            $(pub $field: i32,)*
        }

        impl crate::messages::Outgoing for $name {
            const NAME: &'static str = $wire;
            fn write(&self, _w: &mut crate::wire::Writer) {
                $(_w.int(self.$field);)*
            }
        }
    };
}

mod arena;
mod chat;
mod directory;
mod ending;
mod events;
mod level;
mod lobby;
mod objects;
mod play;
mod scores;
mod status;
#[cfg(test)]
mod tests;
mod tokens;

pub use arena::*;
pub use chat::*;
pub use directory::*;
pub use ending::*;
pub use events::*;
pub use level::*;
pub use lobby::*;
pub use objects::*;
pub use play::*;
pub use scores::*;
pub use status::*;
pub use tokens::*;

use crate::wire::{Reader, WireError, WireResult, Writer};

pub const SNOW_WAR_GAME_TYPE: i32 = 0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum GameMode {
    #[default]
    Teams,
    DeathMatch,
    Cooperative,
}

impl GameMode {
    pub fn from_team_count(teams: i32) -> Self {
        if teams == 1 { Self::DeathMatch } else { Self::Teams }
    }

    pub fn from_wire(value: i32) -> WireResult<Self> {
        match value {
            0 => Ok(Self::Teams),
            1 => Ok(Self::DeathMatch),
            2 => Ok(Self::Cooperative),
            other => Err(WireError::Unsupported(other)),
        }
    }

    pub fn to_wire(self) -> i32 {
        match self {
            Self::Teams => 0,
            Self::DeathMatch => 1,
            Self::Cooperative => 2,
        }
    }

    fn parse_or(r: &mut Reader, fallback: Self) -> WireResult<Self> {
        if r.remaining() > 0 { Self::from_wire(r.int()?) } else { Ok(fallback) }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum SnowmanOutcome {
    #[default]
    Pending,
    Defended,
    Destroyed,
    Aborted,
}

impl SnowmanOutcome {
    pub fn from_wire(value: i32) -> WireResult<Self> {
        match value {
            0 => Ok(Self::Pending),
            1 => Ok(Self::Defended),
            2 => Ok(Self::Destroyed),
            3 => Ok(Self::Aborted),
            other => Err(WireError::Unsupported(other)),
        }
    }

    pub fn to_wire(self) -> i32 {
        match self {
            Self::Pending => 0,
            Self::Defended => 1,
            Self::Destroyed => 2,
            Self::Aborted => 3,
        }
    }
}

fn parse_list<T>(r: &mut Reader, parse: impl Fn(&mut Reader) -> WireResult<T>) -> WireResult<Vec<T>> {
    (0..r.int()?.max(0)).map(|_| parse(r)).collect()
}

fn write_list<T>(w: &mut Writer, items: &[T], write: impl Fn(&T, &mut Writer)) {
    w.int(items.len() as i32);
    for item in items {
        write(item, w);
    }
}
