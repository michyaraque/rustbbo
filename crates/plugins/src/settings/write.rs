//! Writes anything a plugin saves as JSON, also what `serde_json` refuses or changes: maps with any key, `Some(None)` and
//! numbers that are not one.

use std::fmt::{self, Display};

use serde::ser::{
    Error as _, SerializeMap, SerializeSeq, SerializeStruct, SerializeStructVariant, SerializeTuple, SerializeTupleStruct,
    SerializeTupleVariant,
};
use serde::{Serialize, Serializer};
use serde_json::{Map, Number, Value};

/// Why something could not be written: only what a type says of itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteError(String);

impl Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for WriteError {}

impl serde::ser::Error for WriteError {
    fn custom<T: Display>(message: T) -> Self {
        Self(message.to_string())
    }
}

pub fn to_value<T: Serialize + ?Sized>(value: &T) -> Result<Value, WriteError> {
    value.serialize(Writer { place: Place::Value })
}

/// The name in the JSON of the key of a map. A text, a number and a choice are written as they are, and anything else as its
/// own JSON.
fn to_key<T: Serialize + ?Sized>(key: &T) -> Result<String, WriteError> {
    Ok(match key.serialize(Writer { place: Place::Key })? {
        Value::String(text) => text,
        other => other.to_string(),
    })
}

/// Whether a value that is there would be read as `None`: a null, or one inside of the lists that say that it is there.
pub(super) fn is_like_nothing(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Array(inside) => matches!(inside.as_slice(), [only] if is_like_nothing(only)),
        _ => false,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Value,
    /// An `Option` in a key says whether it is there, because every key is a text.
    Key,
}

#[derive(Debug, Clone, Copy)]
struct Writer {
    place: Place,
}

/// A list, a map or a struct while it is written, with the choice of an enum it belongs to.
struct Inside<T> {
    choice: Option<&'static str>,
    written: T,
}

type List = Inside<Vec<Value>>;

struct Fields {
    fields: Inside<Map<String, Value>>,
    key: String,
}

fn chosen(choice: Option<&'static str>, value: Value) -> Value {
    match choice {
        Some(choice) => Value::Object(Map::from_iter([(choice.to_owned(), value)])),
        None => value,
    }
}

fn list(choice: Option<&'static str>, length: usize) -> List {
    Inside { choice, written: Vec::with_capacity(length) }
}

fn fields(choice: Option<&'static str>) -> Fields {
    Fields { fields: Inside { choice, written: Map::new() }, key: String::new() }
}

impl List {
    fn add<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), WriteError> {
        self.written.push(to_value(value)?);
        Ok(())
    }

    fn done(self) -> Value {
        chosen(self.choice, Value::Array(self.written))
    }
}

impl Fields {
    fn add<T: Serialize + ?Sized>(&mut self, name: String, value: &T) -> Result<(), WriteError> {
        self.fields.written.insert(name, to_value(value)?);
        Ok(())
    }

    fn done(self) -> Value {
        chosen(self.fields.choice, Value::Object(self.fields.written))
    }
}

macro_rules! whole_numbers {
    ($($write:ident: $number:ty),*) => {
        $(fn $write(self, number: $number) -> Result<Value, WriteError> {
            Ok(number.into())
        })*
    };
}

impl Serializer for Writer {
    type Ok = Value;
    type Error = WriteError;
    type SerializeSeq = List;
    type SerializeTuple = List;
    type SerializeTupleStruct = List;
    type SerializeTupleVariant = List;
    type SerializeMap = Fields;
    type SerializeStruct = Fields;
    type SerializeStructVariant = Fields;

    whole_numbers!(
        serialize_bool: bool, serialize_i8: i8, serialize_i16: i16, serialize_i32: i32, serialize_i64: i64,
        serialize_u8: u8, serialize_u16: u16, serialize_u32: u32, serialize_u64: u64
    );

    fn serialize_i128(self, number: i128) -> Result<Value, WriteError> {
        Ok(number.to_string().into())
    }

    fn serialize_u128(self, number: u128) -> Result<Value, WriteError> {
        Ok(number.to_string().into())
    }

    fn serialize_f32(self, number: f32) -> Result<Value, WriteError> {
        self.serialize_f64(number.into())
    }

    fn serialize_f64(self, number: f64) -> Result<Value, WriteError> {
        Ok(Number::from_f64(number).map_or_else(|| number.to_string().into(), Value::Number))
    }

    fn serialize_char(self, letter: char) -> Result<Value, WriteError> {
        Ok(letter.to_string().into())
    }

    fn serialize_str(self, text: &str) -> Result<Value, WriteError> {
        Ok(text.into())
    }

    fn serialize_bytes(self, bytes: &[u8]) -> Result<Value, WriteError> {
        Ok(bytes.into())
    }

    fn serialize_none(self) -> Result<Value, WriteError> {
        Ok(Value::Null)
    }

    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<Value, WriteError> {
        let value = to_value(value)?;
        let value = if is_like_nothing(&value) { Value::Array(vec![value]) } else { value };
        Ok(if self.place == Place::Key { value.to_string().into() } else { value })
    }

    fn serialize_unit(self) -> Result<Value, WriteError> {
        Ok(Value::Null)
    }

    fn serialize_unit_struct(self, _: &'static str) -> Result<Value, WriteError> {
        Ok(Value::Null)
    }

    fn serialize_unit_variant(self, _: &'static str, _: u32, choice: &'static str) -> Result<Value, WriteError> {
        Ok(choice.into())
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(self, _: &'static str, value: &T) -> Result<Value, WriteError> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        choice: &'static str,
        value: &T,
    ) -> Result<Value, WriteError> {
        Ok(chosen(Some(choice), to_value(value)?))
    }

    fn serialize_seq(self, length: Option<usize>) -> Result<List, WriteError> {
        Ok(list(None, length.unwrap_or_default()))
    }

    fn serialize_tuple(self, length: usize) -> Result<List, WriteError> {
        Ok(list(None, length))
    }

    fn serialize_tuple_struct(self, _: &'static str, length: usize) -> Result<List, WriteError> {
        Ok(list(None, length))
    }

    fn serialize_tuple_variant(self, _: &'static str, _: u32, choice: &'static str, length: usize) -> Result<List, WriteError> {
        Ok(list(Some(choice), length))
    }

    fn serialize_map(self, _: Option<usize>) -> Result<Fields, WriteError> {
        Ok(fields(None))
    }

    fn serialize_struct(self, _: &'static str, _: usize) -> Result<Fields, WriteError> {
        Ok(fields(None))
    }

    fn serialize_struct_variant(self, _: &'static str, _: u32, choice: &'static str, _: usize) -> Result<Fields, WriteError> {
        Ok(fields(Some(choice)))
    }
}

macro_rules! lists {
    ($($list:ident $add:ident),*) => {
        $(impl $list for List {
            type Ok = Value;
            type Error = WriteError;

            fn $add<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), WriteError> {
                self.add(value)
            }

            fn end(self) -> Result<Value, WriteError> {
                Ok(self.done())
            }
        })*
    };
}

lists!(
    SerializeSeq serialize_element, SerializeTuple serialize_element, SerializeTupleStruct serialize_field,
    SerializeTupleVariant serialize_field
);

macro_rules! structs {
    ($($fields:ident),*) => {
        $(impl $fields for Fields {
            type Ok = Value;
            type Error = WriteError;

            fn serialize_field<T: Serialize + ?Sized>(&mut self, name: &'static str, value: &T) -> Result<(), WriteError> {
                self.add(name.to_owned(), value)
            }

            fn end(self) -> Result<Value, WriteError> {
                Ok(self.done())
            }
        })*
    };
}

structs!(SerializeStruct, SerializeStructVariant);

impl SerializeMap for Fields {
    type Ok = Value;
    type Error = WriteError;

    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), WriteError> {
        self.key = to_key(key)?;
        if self.fields.written.contains_key(&self.key) {
            return Err(WriteError::custom(format!("two keys of the map are written as `{}`", self.key)));
        }
        Ok(())
    }

    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), WriteError> {
        let key = std::mem::take(&mut self.key);
        self.add(key, value)
    }

    fn end(self) -> Result<Value, WriteError> {
        Ok(self.done())
    }
}
