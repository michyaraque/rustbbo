use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use super::{Action, Argument, Missing, Place};

/// The largest number worth saying where the numbers end.
pub const SMALL: i64 = 1_000;

/// What the method of an action asks for in one of its arguments.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Asks {
    User,
    Bot,
    Pet,
    Furni,
    FurniClass,
    Friend,
    Color,
    Tile,
    /// A whole number between two.
    Number {
        least: i64,
        most: i64,
    },
    Decimal,
    Text,
}

impl Asks {
    /// How it is written in Rust.
    pub const fn name(self) -> &'static str {
        match self {
            Self::User => "User",
            Self::Bot => "Bot",
            Self::Pet => "Pet",
            Self::Furni => "Furni",
            Self::FurniClass => "FurniClass",
            Self::Friend => "Friend",
            Self::Color => "Color",
            Self::Tile => "Tile",
            Self::Number { .. } => "number",
            Self::Decimal => "f32",
            Self::Text => "String",
        }
    }

    /// What has to be written for it.
    pub fn expected(self) -> String {
        match self {
            Self::User => "somebody of the room".to_owned(),
            Self::Bot => "a bot of the room".to_owned(),
            Self::Pet => "a pet of the room".to_owned(),
            Self::Furni => "a furni of the room".to_owned(),
            Self::FurniClass => "a furni".to_owned(),
            Self::Friend => "a friend of yours".to_owned(),
            Self::Color => "a color, such as red or #ff8000".to_owned(),
            Self::Number { least, most } if most <= SMALL => format!("a whole number from {least} to {most}"),
            Self::Number { least: 0, .. } => "a whole number, 0 or more".to_owned(),
            Self::Number { .. } | Self::Tile => "a whole number".to_owned(),
            Self::Decimal => "a number".to_owned(),
            Self::Text => "a text".to_owned(),
        }
    }
}

/// One argument of the method of an action.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parameter {
    /// How the method calls it.
    pub name: Cow<'static, str>,
    /// What it can be.
    pub asks: Asks,
    /// Whether it is an `Option`.
    pub is_optional: bool,
}

impl Argument {
    /// What it is, as it is written in Rust, or nothing when it is only words.
    pub fn name(&self) -> Option<&'static str> {
        Some(match self {
            Self::Nothing | Self::Words(_) => return None,
            Self::User(_) => "User",
            Self::Bot(_) => "Bot",
            Self::Pet(_) => "Pet",
            Self::Furni(_) => "Furni",
            Self::Friend(_) => "Friend",
        })
    }
}

/// How an argument is called for whoever writes it. One the method does not look at has the name of what it is.
fn spoken(name: &str, asks: Asks) -> String {
    let name = name.trim_matches('_').replace('_', " ");
    if name.is_empty() { asks.name().to_lowercase() } else { name }
}

impl Action {
    /// The first of its commands.
    pub fn command(&self) -> Option<&str> {
        self.places.iter().find_map(|place| if let Place::Command(name) = place { Some(name.as_ref()) } else { None })
    }

    /// How its command is written, such as `:timer <minutes> [name]`. `say` translates the name of each argument.
    pub fn usage(&self, say: impl Fn(&str) -> String) -> Option<String> {
        let mut usage = format!(":{}", self.command()?);
        for Parameter { name, asks, is_optional } in self.parameters.iter() {
            let words = if *asks == Asks::Tile { vec!["x".to_owned(), "y".to_owned()] } else { vec![say(&spoken(name, *asks))] };
            for word in words {
                usage.push_str(&if *is_optional { format!(" [{word}]") } else { format!(" <{word}>") });
            }
        }
        Some(usage)
    }

    fn needs(&self) -> String {
        let needed = self.parameters.iter().filter(|parameter| !parameter.is_optional);
        needed.map(|Parameter { name, asks, .. }| format!("`{name}: {}`", asks.name())).collect::<Vec<_>>().join(" and ")
    }

    /// Why it did not run, for whoever writes the plugin.
    pub fn explain(&self, missing: &Missing, given: &Argument) -> String {
        let usage = self.usage(str::to_owned);
        match (missing, given.name(), usage) {
            (Missing::Word, Some(given), _) => format!("it was given a `{given}`, and it asks for {}", self.needs()),
            (Missing::Word, None, Some(usage)) => format!("write it as `{usage}`"),
            (Missing::Word, None, None) => format!("it was given nothing, and it asks for {}", self.needs()),
            (Missing::Other { word, wanted }, _, Some(usage)) => {
                format!("\"{word}\" is not {}. Write it as `{usage}`", wanted.expected())
            }
            (Missing::Other { word, wanted }, _, None) => format!("\"{word}\" is not {}", wanted.expected()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn parameter(name: &'static str, asks: Asks, is_optional: bool) -> Parameter {
        Parameter { name: Cow::Borrowed(name), asks, is_optional }
    }

    #[test]
    fn a_command_says_how_it_is_written() {
        let parameters = vec![parameter("minutes", Asks::Decimal, false), parameter("room_name", Asks::Text, true)];
        let places = vec![Place::Command("timer".into())];
        let action = Action { parameters: parameters.into(), places: places.into(), ..Action::default() };
        assert_eq!(action.usage(str::to_owned).as_deref(), Some(":timer <minutes> [room name]"));
        assert_eq!(action.usage(|name| name.to_uppercase()).as_deref(), Some(":timer <MINUTES> [ROOM NAME]"));
        let tile = Action { parameters: vec![parameter("to", Asks::Tile, false)].into(), ..action };
        assert_eq!(tile.usage(str::to_owned).as_deref(), Some(":timer <x> <y>"));
        assert_eq!(Action::default().usage(str::to_owned), None);
    }

    #[test]
    fn what_did_not_run_says_what_it_was_given_and_what_it_asks_for() {
        let minutes = parameter("minutes", Asks::Number { least: 0, most: 255 }, false);
        let places = vec![Place::Command("timer".into())];
        let timer = Action { parameters: vec![minutes].into(), places: places.into(), ..Action::default() };
        let words = |words: &str| Argument::Words(words.to_owned());
        assert_eq!(timer.explain(&Missing::Word, &words("")), "write it as `:timer <minutes>`");
        let wrong = Missing::Other { word: "doce".into(), wanted: timer.parameters[0].asks };
        assert_eq!(timer.explain(&wrong, &words("doce")), "\"doce\" is not a whole number from 0 to 255. Write it as `:timer <minutes>`");
        let given = Argument::User(crate::objects::User::from("Pip"));
        assert_eq!(timer.explain(&Missing::Word, &given), "it was given a `User`, and it asks for `minutes: number`");
    }
}
