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
#[cfg(any(not(target_family = "wasm"), feature = "host"))]
#[doc(hidden)]
pub mod hosts;
pub mod keys;
pub mod later;
#[cfg(any(not(target_family = "wasm"), feature = "host"))]
#[doc(hidden)]
pub mod limits;
pub mod looks;
pub mod market;
pub mod message;
#[cfg(any(not(target_family = "wasm"), feature = "host"))]
#[doc(hidden)]
pub mod needs;
pub mod objects;
pub mod overlay;
pub mod packets;
pub mod permission;
#[cfg(any(not(target_family = "wasm"), feature = "host"))]
#[doc(hidden)]
pub mod phrases;
pub mod program;
pub mod progress;
#[cfg(any(not(target_family = "wasm"), feature = "host"))]
#[doc(hidden)]
pub mod requests;
#[doc(hidden)]
pub mod rhythm;
pub mod room;
pub mod rooms;
pub mod settings;
#[cfg(any(not(target_family = "wasm"), feature = "host"))]
pub mod testing;
pub mod tools;
pub mod ui;
pub mod windows;
pub mod wire;

pub use plugin_macros::{Choice, ToolInput, actions, events, image, part, plugin, saved, view};
#[doc(hidden)]
pub use serde;

/// Changes when a plugin built before stops working with the client.
pub const API: u32 = 1;

/// Grows when the API gains something and what was built before goes on working. `tests/format.rs` says when.
pub const ADDITIONS: u32 = 15;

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
    pub use crate::tools::{CatalogueTools, FloorTools, FurniTools, InventoryTools, PluginTools, RoomTools, ToolInput, UserTools, WiredTools};
    pub use crate::ui::{CanvasTouch, Cell, Choice, Gesture, Icon, Image, Point, Scrollbar, Side, Sight, Sketch, SlotTouch, Style, Tone, Ui};
    pub use crate::windows::{Page, ScreenPart};
    pub use crate::{Choice, ToolInput, actions, events, image, log, part, plugin, saved, view};
    #[doc(hidden)]
    pub use plugin_macros::{ask, command, confirm, every, key, menu, overlay, panel, settings, tab, tool, toolbar, window};
}
