#![deny(unsafe_code)]

pub mod browser;
pub mod clock;
mod exchange;
#[cfg(not(target_family = "wasm"))]
mod native;
pub mod update;
#[cfg(target_family = "wasm")]
mod web;

pub const RUNS_IN_A_PAGE: bool = cfg!(target_family = "wasm");

#[cfg(not(target_family = "wasm"))]
pub mod console {
    pub use crate::imp::console::join;
}

pub mod deeplink {
    pub use crate::exchange::LinkHandler;
    pub use crate::imp::deeplink::{Mailbox, claim, deliver, is_claimed, is_supported, release};
}

pub mod http {
    pub use crate::exchange::RequestError;
    pub use crate::imp::http::{Client, Stranger};
}

pub mod local {
    pub use crate::exchange::{Method, Received, Request, Response};
    pub use crate::imp::local::{Listener, Peer, Visitor, serve};
}

pub mod notice {
    pub use crate::exchange::Failure;
    pub use crate::imp::notice::failed;
}

pub mod standing {
    pub use crate::exchange::{Speed, Standing, Urgency};
}

pub mod socket {
    pub use crate::exchange::{Endpoint, NetEvent};
    pub use crate::imp::socket::Transport;
}

pub mod watchdog {
    pub use crate::imp::watchdog::{Journal, Watchdog};
}

pub mod program {
    pub use crate::imp::program::read_ahead;
}

pub mod vitals {
    pub use crate::exchange::Vitals;
}

pub mod usage {
    pub use crate::exchange::Usage;
    pub use crate::imp::usage::Meter;
}

#[cfg(not(target_family = "wasm"))]
use native as imp;
#[cfg(target_family = "wasm")]
use web as imp;

pub use imp::{cache, clipboard, files, storage, task};
