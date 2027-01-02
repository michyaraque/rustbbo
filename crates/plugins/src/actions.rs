//! Where the methods of a plugin appear.

use std::borrow::Cow;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::api::Friend;
use crate::keys::Shortcut;
use crate::objects::User;
use crate::overlay::Overlay;
use crate::program::Part;
use crate::room::{Bot, Furni, Pet};
use crate::tools::Tool;
use crate::ui::{Image, Ui};
use crate::windows::Page;

mod asks;
mod given;

#[doc(hidden)]
pub use self::asks::{Asks, Parameter, SMALL};
pub use self::given::Given;

choices! {
    /// A menu that opens over something of the room.
    Menu {
        /// The menu of another user. The method receives the `User`.
        User,
        /// Your own menu. The method receives your `User`.
        Me,
        /// The menu of a bot. The method receives the `Bot`.
        Bot,
        /// The menu of a pet. The method receives the `Pet`.
        Pet,
        /// The menu of a furni of the floor. The method receives the `Furni`.
        Furni,
        /// The menu of a friend, in the friend list with the right button and in the friend bar. The method receives the
        /// `Friend`.
        Friend,
    }
}

choices! {
    /// A place beside the room where a view of the plugin can be.
    Panel {
        /// In the information of a user that is selected. The method can receive the `User` after the `Ui`.
        User,
        /// In the information of a furni that is selected, on the floor or on a wall. The method can receive the `Furni` after the `Ui`.
        Furni,
        /// In the column on the right, always there.
        Side,
        /// In the information of a pet that is selected. The method can receive the `Pet` after the `Ui`.
        Pet,
        /// In the information of a bot that is selected. The method can receive the `Bot` after the `Ui`.
        Bot,
        /// In a strip over the chat box, as wide as what it has, that the player can move by its left side. A `ui.title` is written
        /// above it.
        Bottom,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Place {
    /// `#[key(Key::F6)]` or `#[key(Modifier::Ctrl, Key::B)]`: that key runs the method. The player can choose another key.
    Key(Shortcut),
    /// `#[command("clone")]`: writing `:clone` in the chat runs the method. The words behind it are what the method receives.
    Command(Cow<'static, str>),
    /// `#[menu(Menu::User, "Copy the look")]`: an entry of the menu of a user, a bot, a pet, a furni or a friend, which the method
    /// receives. `icon = "look.png"` gives it an image of `images/`, and in the friend bar it is then one more button of the card.
    Menu { at: Menu, label: Cow<'static, str> },
    /// `#[toolbar("icon.png", "Butler")]`: an icon of `images/` in the bottom bar, with a text when the pointer is over it.
    /// `count = self.unread` writes a number on the icon, and `active = self.is_on` lights it while something is on.
    Toolbar { icon: Image, tip: Cow<'static, str> },
    /// `#[every(Duration::from_secs(1))]`: the method runs when the plugin starts and then again each time that much passes.
    Every(Duration),
    /// `#[window("Butler", width = 320)]`: a window that the method draws. `height = 200` gives it a fixed height and
    /// `resizable = true` lets the player change its size.
    Window { title: Cow<'static, str>, width: u32, height: u32, is_resizable: bool },
    /// `#[tab(Page::Settings, "Butler")]`: a page in the settings of the client that the method draws. Only that window
    /// takes pages.
    Tab { at: Page, label: Cow<'static, str> },
    /// `#[settings]`: what the method draws is the settings of the plugin, in the window of the plugins.
    Settings,
    /// `#[panel(Panel::User, "Notes")]`: a part of the information of who or what is selected, or of the column on the right, that
    /// the method draws. `#[panel(Page::Friends, "Notes")]` is one at the end of a window of the client.
    Panel { at: Panel, label: Cow<'static, str> },
    /// `#[overlay]`: the method draws over the room.
    Overlay,
    #[doc(hidden)]
    MenuIcon { at: Menu, icon: Image, label: Cow<'static, str> },
}

/// What a method adds to a menu.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MenuEntry<'p> {
    pub at: Menu,
    pub label: &'p str,
    pub icon: Option<&'p Image>,
}

impl Place {
    /// Whether it shows what the method draws, instead of running it.
    pub fn is_view(&self) -> bool {
        matches!(self, Self::Window { .. } | Self::Tab { .. } | Self::Settings | Self::Panel { .. })
    }

    #[doc(hidden)]
    pub fn in_menu(&self) -> Option<MenuEntry<'_>> {
        match self {
            Self::Menu { at, label } => Some(MenuEntry { at: *at, label, icon: None }),
            Self::MenuIcon { at, icon, label } => Some(MenuEntry { at: *at, label, icon: Some(icon) }),
            _ => None,
        }
    }
}

/// A method of a plugin and the places where it appears.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Action {
    /// The struct it is written for: the plugin or one of its parts.
    pub owner: Cow<'static, str>,
    pub name: Cow<'static, str>,
    pub help: Cow<'static, str>,
    /// What the user is asked before it runs, or nothing.
    pub confirm: Cow<'static, str>,
    /// What the user is asked to write when nothing was given, or nothing.
    pub ask: Cow<'static, str>,
    pub places: Cow<'static, [Place]>,
    /// The places that have to be asked for their condition or their number.
    pub asked: Cow<'static, [u32]>,
    /// What the method asks for, without the `Ui` or the `Overlay`.
    pub parameters: Cow<'static, [Parameter]>,
}

impl Action {
    /// What tells it from the actions of the other parts of the plugin.
    pub fn path(&self) -> String {
        format!("{}::{}", self.owner, self.name)
    }

    pub fn is_called(&self, path: &str) -> bool {
        path.split_once("::") == Some((&self.owner, &self.name))
    }
}

/// Whether an action is in a place now, and how its icon is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub is_shown: bool,
    pub is_active: bool,
    pub count: u32,
}

impl Default for Offer {
    fn default() -> Self {
        Self { is_shown: true, is_active: false, count: 0 }
    }
}

/// What an action was used on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Argument {
    Nothing,
    Words(String),
    User(User),
    Bot(Bot),
    Pet(Pet),
    Furni(Furni),
    Friend(Friend),
}

/// Why an action could not run: what it needed was not there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Missing {
    /// Nothing was given for it.
    Word,
    /// This was written, and it is not one of those it asks for.
    Other { word: String, wanted: Asks },
}

/// Why an action has not run.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Halt {
    Missing(Missing),
    /// It has everything but what `#[ask("…")]` asks the user to write.
    Unanswered,
    /// It has everything, and the user has not said yes to its `#[confirm("…")]`.
    Unconfirmed,
}

impl From<Missing> for Halt {
    fn from(missing: Missing) -> Self {
        Self::Missing(missing)
    }
}

/// What the user has already answered to the questions of an action.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Replies {
    /// What they wrote for its `#[ask("…")]`.
    pub text: Option<String>,
    /// Whether they said yes to its `#[confirm("…")]`.
    pub is_sure: bool,
}

impl Missing {
    fn other(word: String, wanted: Asks) -> Self {
        Self::Other { word, wanted }
    }
}

#[doc(hidden)]
pub struct Arguments {
    object: Argument,
    words: String,
    replies: Replies,
}

impl Arguments {
    pub fn new(given: Argument) -> Self {
        let replies = Replies::default();
        match given {
            Argument::Words(words) => Self { object: Argument::Nothing, words: words.trim().to_owned(), replies },
            object => Self { object, words: String::new(), replies },
        }
    }

    /// The same, when the user has already answered something.
    pub fn with(given: Argument, replies: Replies) -> Self {
        Self { replies, ..Self::new(given) }
    }

    pub fn take<T: Given>(&mut self) -> Result<T, Missing> {
        T::given(self)
    }

    /// The last argument of an action with `#[ask("…")]`: what was given for it, or what the user has written.
    pub fn take_asked<T: Given>(&mut self) -> Result<T, Halt> {
        if let Some(text) = self.replies.text.take() {
            (self.object, self.words) = (Argument::Nothing, text.trim().to_owned());
            return Ok(T::given(self)?);
        }
        if self.words.is_empty() && self.object == Argument::Nothing {
            return Err(Halt::Unanswered);
        }
        T::given(self).map_err(|missing| if missing == Missing::Word { Halt::Unanswered } else { missing.into() })
    }

    /// Goes on when the user has said yes to `#[confirm("…")]`.
    pub fn confirmed(&self) -> Result<(), Halt> {
        if self.replies.is_sure { Ok(()) } else { Err(Halt::Unconfirmed) }
    }

    /// The one of the menu, when it is what is wanted. It is only given once.
    fn object<T>(&mut self, wanted: impl FnOnce(&Argument) -> Option<T>) -> Option<T> {
        let found = wanted(&self.object)?;
        self.object = Argument::Nothing;
        Some(found)
    }

    fn line(&mut self) -> Result<String, Missing> {
        let line = std::mem::take(&mut self.words);
        if line.is_empty() { Err(Missing::Word) } else { Ok(line) }
    }

    fn word(&mut self) -> Result<String, Missing> {
        let (word, rest) = self.words.split_once(' ').unwrap_or((&self.words, ""));
        let (word, rest) = (word.to_owned(), rest.trim_start().to_owned());
        self.words = rest;
        if word.is_empty() { Err(Missing::Word) } else { Ok(word) }
    }
}

/// Written by `#[actions]`. Its name is what Rust says when a struct has two.
#[doc(hidden)]
pub trait OnlyOneActionsForEachStruct: Part {
    const ACTIONS: &'static [Action];

    #[doc(hidden)]
    const TOOLS: &'static [Tool<Self>];

    #[doc(hidden)]
    const SHARED_TOOLS: &'static [Tool<Self>];

    #[doc(hidden)]
    fn run(&mut self, action: usize, given: &mut Arguments) -> Result<(), Halt>;

    #[doc(hidden)]
    fn view(&mut self, action: usize, given: &mut Arguments, ui: &mut Ui) -> Result<(), Missing>;

    #[doc(hidden)]
    fn overlay(&mut self, action: usize, over: &mut Overlay);

    #[doc(hidden)]
    fn offer(&mut self, action: usize, place: usize, given: &mut Arguments) -> Result<Offer, Missing>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_of_a_command_are_shared_among_the_arguments() {
        let mut given = Arguments::new(Argument::Words("  12 hola a todos ".into()));
        assert_eq!((given.take(), given.take()), (Ok(12), Ok(Some("hola a todos".to_owned()))));
        assert_eq!((given.take::<Option<i32>>(), given.take::<i32>()), (Ok(None), Err(Missing::Word)));
        assert_eq!(
            Arguments::new(Argument::Words("doce".into())).take::<i32>(),
            Err(Missing::Other { word: "doce".into(), wanted: i32::ASKS })
        );
    }

    #[test]
    fn what_a_menu_gives_is_only_given_once() {
        let pip = User { name: "Pip".into(), ..User::default() };
        let mut given = Arguments::new(Argument::User(pip.clone()));
        assert_eq!((given.take(), given.take()), (Ok(pip), Ok(String::new())));
    }

    #[test]
    fn what_is_asked_is_the_last_argument_and_only_when_it_was_not_given() {
        let words = |words: &str, text: Option<&str>| {
            Arguments::with(Argument::Words(words.into()), Replies { text: text.map(str::to_owned), is_sure: false })
        };
        let both = |mut given: Arguments| Ok::<_, Halt>((given.take::<u8>()?, given.take_asked::<String>()?));
        assert_eq!(both(words("4", None)), Err(Halt::Unanswered));
        assert_eq!(both(words("four", None)), Err(Missing::other("four".into(), u8::ASKS).into()));
        assert_eq!(both(words("4 cups of tea", None)), Ok((4, "cups of tea".into())));
        assert_eq!(both(words("4", Some(" cups "))), Ok((4, "cups".into())));
        assert_eq!(both(words("4", Some(""))), Ok((4, String::new())));
        let pip = || User { name: "Pip".into(), ..User::default() };
        assert_eq!(Arguments::new(Argument::User(pip())).take_asked::<String>(), Ok("Pip".into()));
        assert_eq!(Arguments::new(Argument::User(pip())).take_asked::<u8>(), Err(Halt::Unanswered));
        assert_eq!(words("", None).confirmed(), Err(Halt::Unconfirmed));
    }
}
