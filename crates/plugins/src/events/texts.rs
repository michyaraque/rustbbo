use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::color::Color;
use crate::room::Held;

choices! {
    /// Where a text is read.
    TextPlace {
        /// A bubble of the room: what somebody says, and what a wired shows.
        Bubble,
        /// The history of the chat.
        History,
        /// A note of a wall.
        Note,
        /// A private message. It comes in the event `message_shown`.
        PrivateMessage,
        /// The motto of a user, in their card or in their profile.
        Motto,
        /// The description of a room or of its event.
        RoomDescription,
        /// The description of a group.
        GroupDescription,
        /// A message of the forum of a group.
        ForumMessage,
        /// What somebody says in a scene of the wired.
        WiredSpeech,
    }
}

choices! {
    /// How the words that can be clicked look. Under the pointer all of them light up.
    WordLook {
        /// Always underlined.
        Underlined,
        /// Like the rest of the text until the pointer is over them.
        Plain,
    }
}

/// Some words of a text that can be clicked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClickableWords {
    /// The byte of the text where they start.
    pub start: usize,
    /// The byte of the text after them.
    pub end: usize,
    /// How they look.
    pub look: WordLook,
    /// Another colour for their line and their light.
    pub color: Option<Color>,
    /// What is said while the pointer is over them. Nothing is shown when it is empty.
    pub tip: String,
}

impl ClickableWords {
    /// Gives another colour to their line and their light.
    pub fn color(&mut self, color: Color) -> &mut Self {
        self.color = Some(color);
        self
    }

    /// Says something while the pointer is over them.
    pub fn tip(&mut self, tip: impl ToString) -> &mut Self {
        self.tip = tip.to_string();
        self
    }
}

/// A text is about to be read. When it is cancelled, none of its words can be clicked.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShownText {
    /// The text as it is seen, without its marks for colours or bold letters.
    pub text: String,
    /// Where it is.
    pub place: TextPlace,
    /// The name of who wrote it. It is empty when it is not known, as in a note.
    pub name: String,
    /// The number of who wrote it, when it is a user and it is known.
    pub user_id: Option<i32>,
    /// Whether you wrote it.
    pub is_mine: bool,
    /// The words of it that can be clicked. `text.make_clickable(…)` adds some.
    pub clickable: Vec<ClickableWords>,
}

impl ShownText {
    /// The text of a bubble, for the tests of a plugin.
    pub fn said(name: &str, text: &str) -> Self {
        Self::new(text.to_owned(), TextPlace::Bubble, name.to_owned(), None, false, Vec::new())
    }

    /// Each word of the text and where it is, to give it to `make_clickable`. Spaces and line breaks part them.
    pub fn words(&self) -> Vec<(Range<usize>, String)> {
        let start = |word: &str| word.as_ptr() as usize - self.text.as_ptr() as usize;
        self.text.split_whitespace().map(|word| (start(word)..start(word) + word.len(), word.to_owned())).collect()
    }

    /// Lets the player click a part of the text, which wakes the event `words_clicked`. It is lit while the pointer is over it.
    ///
    /// It gives the words back to add a colour or a tip: `text.make_clickable(at, look).tip("Copies it")`.
    pub fn make_clickable(&mut self, part: Range<usize>, look: WordLook) -> &mut ClickableWords {
        self.clickable.push(ClickableWords { start: part.start, end: part.end, look, color: None, tip: String::new() });
        let last = self.clickable.len() - 1;
        &mut self.clickable[last]
    }
}

/// Some words that this plugin made clickable have been clicked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WordsClicked {
    /// The words.
    pub words: String,
    /// The byte of the text where they start.
    pub start: usize,
    /// The whole text where they are.
    pub text: String,
    /// Where that text is.
    pub place: TextPlace,
    /// The name of who wrote it. It is empty when it is not known, as in a note.
    pub name: String,
    /// The number of who wrote it, when it is a user and it is known.
    pub user_id: Option<i32>,
    /// Whether you wrote it.
    pub is_mine: bool,
    /// The keys that are held.
    pub held: Held,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_word_says_where_it_is() {
        let shown = ShownText::said("Pip", " ¡di :vida\ry ya");
        let words = shown.words();
        assert!(words.iter().all(|(at, word)| shown.text[at.clone()] == **word));
        assert_eq!(words.iter().map(|(_, word)| word.as_str()).collect::<Vec<_>>(), ["¡di", ":vida", "y", "ya"]);
    }
}
