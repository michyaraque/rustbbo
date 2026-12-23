use serde::{Deserialize, Serialize};

use crate::bubbles::{Bubble, Speaker, Voice};
use crate::color::Color;
use crate::objects::User;

/// The colours that can be written before a line, as in `@red@hello`.
#[doc(hidden)]
pub const INKS: [&str; 8] = ["red", "orange", "yellow", "green", "cyan", "blue", "purple", "pink"];

fn has(text: &str, words: &str) -> bool {
    text.to_lowercase().contains(&words.to_lowercase())
}

/// A line of the chat of the room.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    /// Who said it, when it was a user.
    pub user: Option<User>,
    /// The name of who said it, also when it is a pet or a bot.
    pub name: String,
    /// Whether a user, a pet or a bot said it.
    pub speaker: Speaker,
    /// Whether it was you.
    pub is_mine: bool,
    /// What was said. You can change it.
    pub text: String,
    /// Whether it was said, shouted or whispered.
    pub voice: Voice,
    /// The bubble it is shown with. You can change it.
    pub bubble: Bubble,
    /// Another colour for the text.
    pub text_color: Option<Color>,
    /// Another colour for the part of the bubble that takes the one of the clothes.
    pub bubble_color: Option<Color>,
    /// Leaves it out of the screen, but not out of the history.
    pub only_history: bool,
}

impl Line {
    /// A plain line somebody says, for the tests of a plugin.
    pub fn said(name: &str, text: &str) -> Self {
        Self::new(None, name.to_owned(), Speaker::User, false, text.to_owned(), Voice::Say, Bubble::Normal, None, None, false)
    }

    /// Whether the text has these words, in capitals or not.
    pub fn contains(&self, words: &str) -> bool {
        has(&self.text, words)
    }

    /// Takes away the colour that whoever speaks gave to the text.
    pub fn forget_color(&mut self) {
        let plain = INKS.iter().find_map(|ink| self.text.strip_prefix('@')?.strip_prefix(ink)?.strip_prefix('@'));
        if let Some(plain) = plain {
            self.text = plain.trim_start().to_owned();
        }
    }
}

/// Something you are about to say.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Speech {
    /// What you say. You can change it.
    pub text: String,
    /// Whether you say it, shout it or whisper it. You can change it.
    pub voice: Voice,
    /// The name of the user you whisper to. It is empty when you do not whisper. You can change it.
    pub to: String,
    /// The bubble it goes with. You can change it.
    pub bubble: Bubble,
}

impl Speech {
    /// Whether the text has these words, in capitals or not.
    pub fn contains(&self, words: &str) -> bool {
        has(&self.text, words)
    }

    /// Whether it is a command for the room, like `:sit`.
    pub fn is_command(&self) -> bool {
        self.text.starts_with(':')
    }
}

/// The others are about to see whether you are writing.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Typing {
    /// Whether you started, or stopped.
    pub is_typing: bool,
}

/// The text of the chat box changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Written {
    /// What is written now.
    pub text: String,
}

/// Tab was pressed in the chat box.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Completion {
    /// What is written.
    pub text: String,
    /// The texts Tab goes through, one with each press. Add yours whole: `:give Pip`.
    pub options: Vec<String>,
}

/// You wrote too fast and cannot speak for a while.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blocked {
    /// How long it takes.
    pub seconds: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_loses_the_colour_it_was_written_with() {
        let plain = |text: &str| {
            let mut line = Line::said("Pip", text);
            line.forget_color();
            line.text
        };
        assert_eq!([plain("@red@ hello"), plain("@mauve@hello"), plain("a@red@")], ["hello", "@mauve@hello", "a@red@"]);
    }
}
