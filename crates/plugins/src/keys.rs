//! The keys of a shortcut.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::ui::Choice;

choices! {
    /// A key of the keyboard.
    Key {
        /// The F1 key.
        F1,
        /// The F2 key.
        F2,
        /// The F3 key.
        F3,
        /// The F4 key.
        F4,
        /// The F5 key.
        F5,
        /// The F6 key.
        F6,
        /// The F7 key.
        F7,
        /// The F8 key.
        F8,
        /// The F9 key.
        F9,
        /// The F10 key.
        F10,
        /// The F11 key.
        F11,
        /// The F12 key.
        F12,
        /// The A key.
        A,
        /// The B key.
        B,
        /// The C key.
        C,
        /// The D key.
        D,
        /// The E key.
        E,
        /// The F key.
        F,
        /// The G key.
        G,
        /// The H key.
        H,
        /// The I key.
        I,
        /// The J key.
        J,
        /// The K key.
        K,
        /// The L key.
        L,
        /// The M key.
        M,
        /// The N key.
        N,
        /// The O key.
        O,
        /// The P key.
        P,
        /// The Q key.
        Q,
        /// The R key.
        R,
        /// The S key.
        S,
        /// The T key.
        T,
        /// The U key.
        U,
        /// The V key.
        V,
        /// The W key.
        W,
        /// The X key.
        X,
        /// The Y key.
        Y,
        /// The Z key.
        Z,
        /// The 0 key.
        Digit0,
        /// The 1 key.
        Digit1,
        /// The 2 key.
        Digit2,
        /// The 3 key.
        Digit3,
        /// The 4 key.
        Digit4,
        /// The 5 key.
        Digit5,
        /// The 6 key.
        Digit6,
        /// The 7 key.
        Digit7,
        /// The 8 key.
        Digit8,
        /// The 9 key.
        Digit9,
        /// The space bar.
        Space,
        /// The Enter key.
        Enter,
        /// The Escape key.
        Escape,
        /// The Tab key.
        Tab,
        /// The key that erases backwards.
        Backspace,
        /// The Delete key.
        Delete,
        /// The Insert key.
        Insert,
        /// The Home key.
        Home,
        /// The End key.
        End,
        /// The Page Up key.
        PageUp,
        /// The Page Down key.
        PageDown,
        /// The up arrow.
        Up,
        /// The down arrow.
        Down,
        /// The left arrow.
        Left,
        /// The right arrow.
        Right,
        /// The + key.
        Plus,
        /// The - key.
        Minus,
        /// The comma key.
        Comma,
        /// The full stop key.
        Period,
        /// The Ctrl key on its own.
        Ctrl,
        /// The Alt key on its own.
        Alt,
        /// The Shift key on its own.
        Shift,
    }
}

choices! {
    /// A key held while another one is pressed.
    Modifier {
        /// The Ctrl key, Cmd on a Mac.
        Ctrl,
        /// The Alt key, Option on a Mac.
        Alt,
        /// The Shift key.
        Shift,
    }
}

/// A key, alone or with Ctrl, Alt or Shift held. Written as a text it is what the player reads: `Ctrl + B`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Shortcut {
    /// What is held, when something is.
    pub modifier: Option<Modifier>,
    /// The key that is pressed.
    pub key: Key,
}

impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(modifier) = self.modifier {
            write!(f, "{} + ", modifier.name())?;
        }
        let name = self.key.label();
        f.write_str(name.strip_prefix("Digit").unwrap_or(&name))
    }
}

impl Key {
    /// Whether it writes a letter or a sign in the chat, so that it cannot do anything else on its own.
    const fn writes(self) -> bool {
        use Key::*;
        matches!(self, A | B | C | D | E | F | G | H | I | J | K | L | M | N | O | P | Q | R | S | T | U | V | W | X | Y | Z)
            || matches!(self, Digit0 | Digit1 | Digit2 | Digit3 | Digit4 | Digit5 | Digit6 | Digit7 | Digit8 | Digit9)
            || matches!(self, Space | Plus | Minus | Comma | Period)
    }
}

impl Shortcut {
    /// The one of `#[key]`, which has to be a key that can run something.
    #[doc(hidden)]
    #[track_caller]
    pub const fn of_place(shortcut: Self) -> Self {
        assert!(
            !shortcut.key.writes() || matches!(shortcut.modifier, Some(Modifier::Ctrl | Modifier::Alt)),
            "this key writes in the chat, so it never runs the method: use another one such as `Key::F6`, or add `Modifier::Ctrl`"
        );
        shortcut
    }

    /// A key on its own.
    pub const fn new(key: Key) -> Self {
        Self { modifier: None, key }
    }

    /// A key with another one held.
    pub const fn with(modifier: Modifier, key: Key) -> Self {
        Self { modifier: Some(modifier), key }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_is_read_as_the_keyboard_says_it() {
        let written = [Shortcut::new(Key::F6), Shortcut::with(Modifier::Ctrl, Key::Digit4), Shortcut::with(Modifier::Shift, Key::PageUp)];
        assert_eq!(written.map(|shortcut| shortcut.to_string()), ["F6", "Ctrl + 4", "Shift + Page up"]);
    }
}
