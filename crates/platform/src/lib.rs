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

#[cfg(not(target_family = "wasm"))]
pub mod faults {
    pub use crate::exchange::Fault;
    pub use crate::imp::faults::watch;
}

pub mod folder {
    pub use crate::exchange::FolderEntry as Entry;
    #[cfg(target_family = "wasm")]
    pub use crate::imp::folder::choose;
    pub use crate::imp::folder::{find, list, read, remove, remove_all, rename, write};
}

pub mod handed {
    pub use crate::imp::handed::{ask, listen, next};
}

pub mod http {
    pub use crate::exchange::{Call, Method, Reply, RequestError, Route};
    pub use crate::imp::http::{Client, Stranger};
    #[cfg(not(target_family = "wasm"))]
    pub use crate::imp::trust::agent;
}

pub mod language {
    pub fn preferred() -> Option<String> {
        crate::imp::language::tag().as_deref().and_then(primary)
    }

    fn primary(tag: &str) -> Option<String> {
        let code = tag.split(['-', '_', '.', '@']).next()?;
        let is_code = (2..=3).contains(&code.len()) && code.bytes().all(|letter| letter.is_ascii_alphabetic());
        is_code.then(|| code.to_ascii_lowercase())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_language_is_the_first_part_of_the_tag() {
            assert_eq!(primary("es-ES").as_deref(), Some("es"));
            assert_eq!(primary("PT_br.UTF-8").as_deref(), Some("pt"));
            assert_eq!(primary("fil").as_deref(), Some("fil"));
            assert_eq!((primary("C"), primary("POSIX"), primary("")), (None, None, None));
        }
    }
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
    pub use crate::exchange::{Errand, Launch, RunError};
    pub use crate::imp::program::{CLOSED, Opened, find, open, read_ahead, run};
}

pub mod vault {
    pub use crate::exchange::VaultError;
    pub use crate::imp::vault::{forget, read, save};
}

pub mod vitals {
    pub use crate::exchange::Vitals;
}

pub mod usage {
    pub use crate::exchange::{Load, Usage};
    pub use crate::imp::usage::Meter;
}

#[cfg(not(target_family = "wasm"))]
use native as imp;
#[cfg(target_family = "wasm")]
use web as imp;

pub use imp::{cache, clipboard, files, storage, task};
