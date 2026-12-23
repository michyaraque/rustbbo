use super::{Argument, Arguments, Asks, Missing};
use crate::api::{Friend, Friends, Furniture, Room, Users};
use crate::color::Color;
use crate::objects::{Tile, User};
use crate::room::{Bot, Furni, FurniClass, FurniId, Pet};

/// What the method of an action can receive.
#[diagnostic::on_unimplemented(
    message = "the method of an action cannot receive a `{Self}`",
    label = "this cannot come from a command, a key or a menu",
    note = "it can receive a `User`, `Bot`, `Pet`, `Furni`, `FurniClass` or `Tile`, a number (`i32`, `u32`, `u64`, `u8`, `f32`), a `String` with the rest of the line, or an `Option` of any of them"
)]
pub trait Given: Sized {
    #[doc(hidden)]
    const ASKS: Asks;

    #[doc(hidden)]
    const IS_OPTIONAL: bool = false;

    #[doc(hidden)]
    fn given(arguments: &mut Arguments) -> Result<Self, Missing>;
}

/// The one of the menu, the one with the name that was written, or the selected one when nothing was written.
impl Given for User {
    const ASKS: Asks = Asks::User;

    fn given(arguments: &mut Arguments) -> Result<Self, Missing> {
        if let Some(user) = arguments.object(|object| if let Argument::User(user) = object { Some(user.clone()) } else { None }) {
            return Ok(user);
        }
        let Ok(name) = arguments.word() else { return Users.selected().ok_or(Missing::Word) };
        Users.named(&name).ok_or_else(|| Missing::other(name, Self::ASKS))
    }
}

/// The one of the menu, or the one with the name that was written.
impl Given for Friend {
    const ASKS: Asks = Asks::Friend;

    fn given(arguments: &mut Arguments) -> Result<Self, Missing> {
        if let Some(friend) = arguments.object(|object| if let Argument::Friend(friend) = object { Some(friend.clone()) } else { None }) {
            return Ok(friend);
        }
        let name = arguments.word()?;
        Friends.named(&name).ok_or_else(|| Missing::other(name, Self::ASKS))
    }
}

/// The one of the menu, or the one with the name that was written.
impl Given for Bot {
    const ASKS: Asks = Asks::Bot;

    fn given(arguments: &mut Arguments) -> Result<Self, Missing> {
        if let Some(bot) = arguments.object(|object| if let Argument::Bot(bot) = object { Some(bot.clone()) } else { None }) {
            return Ok(bot);
        }
        let name = arguments.line()?;
        let is_called = |bot: &Self| bot.name.to_lowercase() == name.to_lowercase();
        Room.bots().into_iter().find(is_called).ok_or_else(|| Missing::other(name, Self::ASKS))
    }
}

/// The one of the menu, or the one with the name that was written.
impl Given for Pet {
    const ASKS: Asks = Asks::Pet;

    fn given(arguments: &mut Arguments) -> Result<Self, Missing> {
        if let Some(pet) = arguments.object(|object| if let Argument::Pet(pet) = object { Some(pet.clone()) } else { None }) {
            return Ok(pet);
        }
        let name = arguments.line()?;
        let is_called = |pet: &Self| pet.name.to_lowercase() == name.to_lowercase();
        Room.pets().into_iter().find(is_called).ok_or_else(|| Missing::other(name, Self::ASKS))
    }
}

/// The one of the menu, the one with the name, the code or the number that was written, or the selected one when nothing
/// was written.
impl Given for Furni {
    const ASKS: Asks = Asks::Furni;

    fn given(arguments: &mut Arguments) -> Result<Self, Missing> {
        if let Some(furni) = arguments.object(|object| if let Argument::Furni(furni) = object { Some(furni.clone()) } else { None }) {
            return Ok(furni);
        }
        let Ok(name) = arguments.line() else { return Furniture.selected().ok_or(Missing::Word) };
        let numbered = || Furniture.with_id(FurniId::from(name.parse::<i32>().ok()?));
        let named = Furniture.named(&name).into_iter().next();
        named.or_else(numbered).ok_or_else(|| Missing::other(name, Self::ASKS))
    }
}

/// The one with the name or the code that was written, whether there is one in the room or not.
impl Given for FurniClass {
    const ASKS: Asks = Asks::FurniClass;

    fn given(arguments: &mut Arguments) -> Result<Self, Missing> {
        if let Some(class) = arguments.object(|object| if let Argument::Furni(furni) = object { Some(furni.class.clone()) } else { None }) {
            return Ok(class);
        }
        let name = arguments.line()?;
        Self::named(&name).ok_or_else(|| Missing::other(name, Self::ASKS))
    }
}

/// Its name in English, such as `red`, or its code, such as `#ff8000`.
impl Given for Color {
    const ASKS: Asks = Asks::Color;

    fn given(arguments: &mut Arguments) -> Result<Self, Missing> {
        let word = arguments.word()?;
        Self::named(&word).ok_or_else(|| Missing::other(word, Self::ASKS))
    }
}

/// Two numbers.
impl Given for Tile {
    const ASKS: Asks = Asks::Tile;

    fn given(arguments: &mut Arguments) -> Result<Self, Missing> {
        Ok(Self { x: arguments.take()?, y: arguments.take()? })
    }
}

/// The rest of the line, or the name of the one of the menu.
impl Given for String {
    const ASKS: Asks = Asks::Text;

    fn given(arguments: &mut Arguments) -> Result<Self, Missing> {
        Ok(match std::mem::replace(&mut arguments.object, Argument::Nothing) {
            Argument::User(user) => user.name,
            Argument::Bot(bot) => bot.name,
            Argument::Pet(pet) => pet.name,
            Argument::Furni(furni) => furni.class.name,
            Argument::Friend(friend) => friend.name,
            Argument::Nothing | Argument::Words(_) => std::mem::take(&mut arguments.words),
        })
    }
}

/// The same as without `Option`, but nothing when nothing was written.
impl<T: Given> Given for Option<T> {
    const ASKS: Asks = T::ASKS;
    const IS_OPTIONAL: bool = true;

    fn given(arguments: &mut Arguments) -> Result<Self, Missing> {
        let has_words = !arguments.words.is_empty();
        if !has_words && arguments.object == Argument::Nothing {
            return Ok(None);
        }
        match T::given(arguments) {
            Err(Missing::Word) if !has_words => Ok(None),
            given => given.map(Some),
        }
    }
}

/// The largest number of a type, as far as it can be told.
const fn most(number: u64) -> i64 {
    if number > i64::MAX as u64 { i64::MAX } else { number as i64 }
}

macro_rules! numbers {
    ($($number:ty),*) => {
        $(/// A number.
        impl Given for $number {
            const ASKS: Asks = Asks::Number { least: <$number>::MIN as i64, most: most(<$number>::MAX as u64) };

            fn given(arguments: &mut Arguments) -> Result<Self, Missing> {
                let word = arguments.word()?;
                word.parse().map_err(|_| Missing::other(word, Self::ASKS))
            }
        })*
    };
}

numbers!(i32, u8, u32, u64, usize);

/// A number, with decimals or without them.
impl Given for f32 {
    const ASKS: Asks = Asks::Decimal;

    fn given(arguments: &mut Arguments) -> Result<Self, Missing> {
        let word = arguments.word()?;
        word.parse().map_err(|_| Missing::other(word, Self::ASKS))
    }
}
