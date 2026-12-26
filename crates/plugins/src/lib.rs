//! Write a plugin of the client: a struct with its settings, the events it listens to and the places where it appears.
#![deny(unsafe_code)]

extern crate self as plugins;

#[macro_use]
pub mod choices;

pub mod actions;
pub mod api;
pub mod belongings;
pub mod bubbles;
pub mod catalogue;
pub mod collectibles;
pub mod color;
mod drawing;
pub mod events;
#[doc(hidden)]
pub mod files;
pub mod guest;
#[cfg(not(target_family = "wasm"))]
#[doc(hidden)]
pub mod hosts;
pub mod keys;
pub mod later;
#[cfg(not(target_family = "wasm"))]
#[doc(hidden)]
pub mod limits;
pub mod looks;
pub mod market;
pub mod message;
#[cfg(not(target_family = "wasm"))]
#[doc(hidden)]
pub mod needs;
pub mod objects;
pub mod overlay;
pub mod packets;
pub mod permission;
#[cfg(not(target_family = "wasm"))]
#[doc(hidden)]
pub mod phrases;
pub mod program;
pub mod progress;
#[doc(hidden)]
pub mod rhythm;
pub mod room;
pub mod rooms;
pub mod settings;
#[cfg(not(target_family = "wasm"))]
pub mod testing;
pub mod ui;
pub mod windows;
pub mod wire;

pub use plugin_macros::{Choice, actions, events, image, part, plugin, saved, view};
#[doc(hidden)]
pub use serde;

/// Changes when a plugin built before stops working with the client.
pub const API: u32 = 1;

/// Grows when the API gains something and what was built before goes on working. `tests/format.rs` says when.
pub const ADDITIONS: u32 = 7;

/// The section of the program that says for which version it was built, before anything of it runs.
#[doc(hidden)]
pub const API_SECTION: &str = "plugin-api";

/// What that section says: `API` and `ADDITIONS`.
#[doc(hidden)]
pub const API_STAMP: [u8; 8] = {
    let ([a, b, c, d], [e, f, g, h]) = (API.to_le_bytes(), ADDITIONS.to_le_bytes());
    [a, b, c, d, e, f, g, h]
};

/// What every plugin starts with: `use plugins::prelude::*;`.
pub mod prelude {
    pub use std::time::Duration;

    pub use crate::actions::{Menu, Panel};
    pub use crate::api::*;
    pub use crate::belongings::*;
    pub use crate::bubbles::{Bubble, Speaker, Voice};
    pub use crate::collectibles::*;
    pub use crate::color::Color;
    pub use crate::events::{Events, *};
    pub use crate::keys::{Key, Modifier, Shortcut};
    pub use crate::market::*;
    pub use crate::objects::*;
    pub use crate::overlay::{Anchor, Corner, Overlay};
    pub use crate::packets::{Incoming, Outgoing};
    pub use crate::progress::*;
    pub use crate::room::*;
    pub use crate::rooms::*;
    pub use crate::settings::Settings;
    pub use crate::ui::{Choice, Image, Ui};
    pub use crate::windows::{Page, ScreenPart};
    pub use crate::{Choice, actions, events, image, log, part, plugin, saved, view};
    #[doc(hidden)]
    pub use plugin_macros::{ask, command, confirm, every, key, menu, overlay, panel, settings, tab, toolbar, window};
}
