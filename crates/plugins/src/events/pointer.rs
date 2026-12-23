use serde::{Deserialize, Serialize};

use crate::keys::{Key, Modifier, Shortcut};
use crate::objects::Tile;
use crate::room::{Held, Target};

macro_rules! clicks {
    ($($(#[$about:meta])* $name:ident),*) => {
        $($(#[$about])*
        #[plugin_macros::cancellable]
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        pub struct $name {
            /// What is under the pointer.
            pub target: Target,
            /// The tile under the pointer, even when something is over it.
            pub tile: Option<Tile>,
            /// The keys that are held.
            pub held: Held,
        })*
    };
}

clicks! {
    /// You clicked, and nothing happened yet.
    Click,
    /// You clicked twice, and nothing happened yet for the second time.
    DoubleClick,
    /// You clicked with the right button, and nothing happened yet.
    RightClick
}

/// The pointer is over something else.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hover {
    /// What is under the pointer now.
    pub target: Target,
}

/// A key goes down.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyPress {
    /// The key.
    pub key: Key,
    /// The keys that are held with it.
    pub held: Held,
}

impl KeyPress {
    /// The key with what is held, to compare it with one the player chose. Nothing when more than one thing is held.
    pub fn shortcut(&self) -> Option<Shortcut> {
        let Held { ctrl, alt, shift } = self.held;
        let held = [(ctrl, Modifier::Ctrl), (alt, Modifier::Alt), (shift, Modifier::Shift)];
        let mut held = held.into_iter().filter_map(|(is_held, modifier)| is_held.then_some(modifier));
        let modifier = held.next();
        held.next().is_none().then_some(Shortcut { modifier, key: self.key })
    }
}

/// A key goes up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyRelease {
    /// The key.
    pub key: Key,
}
