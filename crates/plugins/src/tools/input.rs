use serde_json::{Value, json};

use super::area::tile;
use super::numbers::id_of;
use crate::api::{Friend, Friends, Furniture, Room, Users};
use crate::color::Color;
use crate::objects::{Tile, User};
use crate::room::{Bot, Furni, FurniClass, Pet};
use crate::settings;
use crate::ui::Choice;

/// What a method with `#[tool]` can receive. `#[derive(ToolInput)]` makes one of a struct of the plugin.
#[diagnostic::on_unimplemented(
    message = "a tool cannot receive a `{Self}`",
    label = "the AI does not know how to write this",
    note = "it can receive a number, a `bool`, a `String`, a `User`, `Bot`, `Pet`, `Friend`, `Furni`, `FurniClass`, `Tile` or `Color`, an enum with `#[derive(Choice)]`, a struct with `#[derive(ToolInput)]`, and a `Vec` or an `Option` of any of them"
)]
pub trait ToolInput: Sized {
    #[doc(hidden)]
    const IS_OPTIONAL: bool = false;

    #[doc(hidden)]
    fn schema() -> Value;

    #[doc(hidden)]
    fn read(value: &Value) -> Result<Self, String>;
}

fn text_of(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.trim().to_owned()).filter(|text| !text.is_empty()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn named<T>(value: &Value, what: &str, find: impl FnOnce(&str) -> Option<T>) -> Result<T, String> {
    let Some(name) = text_of(value) else { return Err(what.to_owned()) };
    find(&name).ok_or_else(|| format!("{what}, and \"{name}\" is not one"))
}

impl ToolInput for String {
    fn schema() -> Value {
        json!({ "type": "string" })
    }

    fn read(value: &Value) -> Result<Self, String> {
        match value {
            Value::String(text) => Ok(text.clone()),
            Value::Number(number) => Ok(number.to_string()),
            _ => Err("a text".to_owned()),
        }
    }
}

impl ToolInput for bool {
    fn schema() -> Value {
        json!({ "type": "boolean" })
    }

    fn read(value: &Value) -> Result<Self, String> {
        value.as_bool().ok_or_else(|| "true or false".to_owned())
    }
}

macro_rules! whole {
    ($($number:ty),*) => {
        $(impl ToolInput for $number {
            fn schema() -> Value {
                json!({ "type": "integer" })
            }

            fn read(value: &Value) -> Result<Self, String> {
                let whole = value.as_i64().or_else(|| value.as_f64().filter(|number| number.fract() == 0.0).map(|number| number as i64));
                whole
                    .and_then(|number| Self::try_from(number).ok())
                    .ok_or_else(|| format!("a whole number from {} to {}", Self::MIN, Self::MAX))
            }
        })*
    };
}

whole!(i32, i64, u8, u32, u64, usize);

impl ToolInput for f32 {
    fn schema() -> Value {
        json!({ "type": "number" })
    }

    fn read(value: &Value) -> Result<Self, String> {
        value.as_f64().map(|number| number as Self).ok_or_else(|| "a number".to_owned())
    }
}

impl ToolInput for Tile {
    fn schema() -> Value {
        json!({ "type": "string", "description": "x,y" })
    }

    fn read(value: &Value) -> Result<Self, String> {
        let part = |name: &str| value.get(name).map(i32::read)?.ok();
        let named = || part("x").zip(part("y")).map(|(x, y)| Self { x, y });
        value.as_str().and_then(tile).or_else(named).ok_or_else(|| "a tile, as 4,7".to_owned())
    }
}

impl ToolInput for Color {
    fn schema() -> Value {
        json!({ "type": "string", "description": "colour: name in English or #ff8000" })
    }

    fn read(value: &Value) -> Result<Self, String> {
        named(value, "a colour, such as red or #ff8000", Self::named)
    }
}

impl ToolInput for User {
    fn schema() -> Value {
        json!({ "type": "string", "description": "name of a user of the room" })
    }

    fn read(value: &Value) -> Result<Self, String> {
        named(value, "the name of a user of the room", |name| Users.named(name))
    }
}

impl ToolInput for Friend {
    fn schema() -> Value {
        json!({ "type": "string", "description": "name of a friend" })
    }

    fn read(value: &Value) -> Result<Self, String> {
        named(value, "the name of a friend", |name| Friends.named(name))
    }
}

impl ToolInput for Bot {
    fn schema() -> Value {
        json!({ "type": "string", "description": "name of a bot of the room" })
    }

    fn read(value: &Value) -> Result<Self, String> {
        named(value, "the name of a bot of the room", |name| Room.bots().into_iter().find(|bot| bot.name.eq_ignore_ascii_case(name)))
    }
}

impl ToolInput for Pet {
    fn schema() -> Value {
        json!({ "type": "string", "description": "name of a pet of the room" })
    }

    fn read(value: &Value) -> Result<Self, String> {
        named(value, "the name of a pet of the room", |name| Room.pets().into_iter().find(|pet| pet.name.eq_ignore_ascii_case(name)))
    }
}

impl ToolInput for Furni {
    fn schema() -> Value {
        json!({ "type": "string", "description": "id of a furni of the room" })
    }

    fn read(value: &Value) -> Result<Self, String> {
        let what = "the id of a furni of the room";
        named(value, what, |text| {
            id_of(text).and_then(|id| Furniture.with_id(id)).or_else(|| {
                let mut found = Furniture.named(text).into_iter();
                found.next().filter(|_| found.next().is_none())
            })
        })
    }
}

impl ToolInput for FurniClass {
    fn schema() -> Value {
        json!({ "type": "string", "description": "code or name of a kind of furni" })
    }

    fn read(value: &Value) -> Result<Self, String> {
        named(value, "the code or the name of a kind of furni", |name| Self::named(name))
    }
}

impl<T: ToolInput> ToolInput for Option<T> {
    const IS_OPTIONAL: bool = true;

    fn schema() -> Value {
        T::schema()
    }

    fn read(value: &Value) -> Result<Self, String> {
        if value.is_null() || value.as_str().is_some_and(|text| text.trim().is_empty()) { Ok(None) } else { T::read(value).map(Some) }
    }
}

impl<T: ToolInput> ToolInput for Vec<T> {
    fn schema() -> Value {
        json!({ "type": "array", "items": T::schema() })
    }

    fn read(value: &Value) -> Result<Self, String> {
        let Some(items) = value.as_array() else { return Err("a list".to_owned()) };
        let read = |(at, item)| T::read(item).map_err(|why| format!("a list, and number {} of it {why}", at + 1));
        items.iter().enumerate().map(read).collect()
    }
}

fn written<T: serde::Serialize>(option: &T) -> Option<String> {
    settings::to_value(option).ok()?.as_str().map(str::to_owned)
}

impl<T: Choice + serde::Serialize> ToolInput for T {
    fn schema() -> Value {
        json!({ "type": "string", "enum": T::OPTIONS.iter().filter_map(written).collect::<Vec<_>>() })
    }

    fn read(value: &Value) -> Result<Self, String> {
        let names = || T::OPTIONS.iter().filter_map(written).collect::<Vec<_>>().join(", ");
        let is_meant =
            |option: &&T| written(*option).is_some_and(|name| value.as_str().is_some_and(|given| given.eq_ignore_ascii_case(&name)));
        T::OPTIONS.iter().find(is_meant).copied().ok_or_else(|| format!("one of {}", names()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::room::Direction;

    #[test]
    fn a_choice_is_one_of_its_names() {
        assert_eq!(Direction::read(&json!("southeast")), Ok(Direction::SouthEast));
        let why = Direction::read(&json!("up")).expect_err("it is not one");
        assert!(why.starts_with("one of North, NorthEast"), "{why}");
        assert_eq!(Direction::schema()["enum"][1], "NorthEast");
    }

    #[test]
    fn numbers_tiles_and_lists_are_read_as_models_write_them() {
        assert_eq!(i32::read(&json!(4.0)), Ok(4));
        assert!(u8::read(&json!(-1)).is_err() && i32::read(&json!(4.5)).is_err());
        assert_eq!(<Vec<Tile>>::read(&json!(["1,2"])), Ok(vec![Tile { x: 1, y: 2 }]));
        let why = <Vec<Tile>>::read(&json!([{ "x": 1, "y": 2 }, { "x": 1 }])).expect_err("the second one is not a tile");
        assert!(why.contains("number 2"), "{why}");
    }
}
