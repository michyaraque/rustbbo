//! Reads what `write` wrote.

use std::fmt::Display;
use std::str::FromStr;

use serde::de::value::StrDeserializer;
use serde::de::{
    DeserializeOwned, DeserializeSeed, Deserializer, EnumAccess, Error as _, IntoDeserializer, MapAccess, SeqAccess, VariantAccess, Visitor,
};
use serde::forward_to_deserialize_any;
use serde_json::{Error, Map, Value, map};

use super::write::is_like_nothing;

pub fn from_value<T: DeserializeOwned>(value: &Value) -> Result<T, Error> {
    T::deserialize(Reader(value))
}

fn parsed<T: FromStr<Err: Display>>(text: &str) -> Result<T, Error> {
    text.parse().map_err(Error::custom)
}

struct Reader<'a>(&'a Value);

struct List<'a>(std::slice::Iter<'a, Value>);

struct Fields<'a> {
    fields: map::Iter<'a>,
    value: Option<&'a Value>,
}

/// The name of a key, which only the type it is read as can understand.
struct Key<'a>(&'a str);

struct Choice<'a> {
    name: &'a str,
    inside: Option<&'a Value>,
}

impl<'a> Reader<'a> {
    fn map(fields: &'a Map<String, Value>) -> Fields<'a> {
        Fields { fields: fields.iter(), value: None }
    }

    fn unlike<'de, V: Visitor<'de>>(&self, visitor: &V) -> Error {
        let seen = match self.0 {
            Value::Null => serde::de::Unexpected::Unit,
            Value::Bool(is_so) => serde::de::Unexpected::Bool(*is_so),
            Value::Number(_) => serde::de::Unexpected::Other("a number"),
            Value::String(text) => serde::de::Unexpected::Str(text),
            Value::Array(_) => serde::de::Unexpected::Seq,
            Value::Object(_) => serde::de::Unexpected::Map,
        };
        Error::invalid_type(seen, visitor)
    }
}

/// The numbers that do not fit in JSON are texts.
macro_rules! written_numbers {
    ($($read:ident $visit:ident),*) => {
        $(fn $read<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
            match self.0 {
                Value::String(text) => visitor.$visit(parsed(text)?),
                _ => self.deserialize_any(visitor),
            }
        })*
    };
}

impl<'de> Deserializer<'de> for Reader<'_> {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self.0 {
            Value::Null => visitor.visit_unit(),
            Value::Bool(is_so) => visitor.visit_bool(*is_so),
            Value::Number(number) => number.deserialize_any(visitor),
            Value::String(text) => visitor.visit_str(text),
            Value::Array(list) => visitor.visit_seq(List(list.iter())),
            Value::Object(fields) => visitor.visit_map(Self::map(fields)),
        }
    }

    written_numbers!(deserialize_f32 visit_f32, deserialize_f64 visit_f64, deserialize_i128 visit_i128, deserialize_u128 visit_u128);

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self.0 {
            Value::Null => visitor.visit_none(),
            Value::Array(inside) if is_like_nothing(self.0) => visitor.visit_some(Self(&inside[0])),
            _ => visitor.visit_some(self),
        }
    }

    fn deserialize_unit_struct<V: Visitor<'de>>(self, _: &'static str, visitor: V) -> Result<V::Value, Error> {
        self.deserialize_any(visitor)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(self, _: &'static str, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(self, _: &'static str, _: &'static [&'static str], visitor: V) -> Result<V::Value, Error> {
        let choice = match self.0 {
            Value::String(name) => Choice { name, inside: None },
            Value::Object(fields) if fields.len() == 1 => {
                let (name, inside) = fields.iter().next().ok_or_else(|| self.unlike(&visitor))?;
                Choice { name, inside: Some(inside) }
            }
            _ => return Err(self.unlike(&visitor)),
        };
        visitor.visit_enum(choice)
    }

    fn deserialize_ignored_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_unit()
    }

    forward_to_deserialize_any! {
        bool i8 i16 i32 i64 u8 u16 u32 u64 char str string bytes byte_buf unit seq tuple tuple_struct map struct identifier
    }
}

impl<'de> SeqAccess<'de> for List<'_> {
    type Error = Error;

    fn next_element_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>, Error> {
        self.0.next().map(|value| seed.deserialize(Reader(value))).transpose()
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.0.len())
    }
}

impl<'de> MapAccess<'de> for Fields<'_> {
    type Error = Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>, Error> {
        let Some((name, value)) = self.fields.next() else { return Ok(None) };
        self.value = Some(value);
        seed.deserialize(Key(name)).map(Some)
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, Error> {
        let value = self.value.take().ok_or_else(|| Error::custom("a value is read after its key"))?;
        seed.deserialize(Reader(value))
    }
}

impl<'de> EnumAccess<'de> for Choice<'_> {
    type Error = Error;
    type Variant = Self;

    fn variant_seed<V: DeserializeSeed<'de>>(self, seed: V) -> Result<(V::Value, Self), Error> {
        let name: StrDeserializer<Error> = self.name.into_deserializer();
        Ok((seed.deserialize(name)?, self))
    }
}

impl Choice<'_> {
    fn inside(&self) -> Result<Reader<'_>, Error> {
        self.inside.map(Reader).ok_or_else(|| Error::custom(format!("`{}` has nothing inside", self.name)))
    }
}

impl<'de> VariantAccess<'de> for Choice<'_> {
    type Error = Error;

    fn unit_variant(self) -> Result<(), Error> {
        self.inside.map_or(Ok(()), |_| Err(Error::custom(format!("`{}` has something inside", self.name))))
    }

    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value, Error> {
        seed.deserialize(self.inside()?)
    }

    fn tuple_variant<V: Visitor<'de>>(self, length: usize, visitor: V) -> Result<V::Value, Error> {
        self.inside()?.deserialize_tuple(length, visitor)
    }

    fn struct_variant<V: Visitor<'de>>(self, fields: &'static [&'static str], visitor: V) -> Result<V::Value, Error> {
        self.inside()?.deserialize_struct("", fields, visitor)
    }
}

impl Key<'_> {
    fn value(&self) -> Result<Value, Error> {
        serde_json::from_str(self.0)
    }
}

/// What is not a text inside of the JSON is read as the JSON it is.
macro_rules! keys {
    ($($read:ident ($($given:ident: $kind:ty),*)),*) => {
        $(fn $read<V: Visitor<'de>>(self, $($given: $kind,)* visitor: V) -> Result<V::Value, Error> {
            Reader(&self.value()?).$read($($given,)* visitor)
        })*
    };
}

impl<'de> Deserializer<'de> for Key<'_> {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_str(self.0)
    }

    keys!(
        deserialize_bool(),
        deserialize_i8(),
        deserialize_i16(),
        deserialize_i32(),
        deserialize_i64(),
        deserialize_u8(),
        deserialize_u16(),
        deserialize_u32(),
        deserialize_u64(),
        deserialize_option(),
        deserialize_unit(),
        deserialize_seq(),
        deserialize_map(),
        deserialize_bytes(),
        deserialize_byte_buf(),
        deserialize_tuple(length: usize),
        deserialize_unit_struct(name: &'static str),
        deserialize_tuple_struct(name: &'static str, length: usize),
        deserialize_struct(name: &'static str, fields: &'static [&'static str])
    );

    fn deserialize_i128<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_i128(parsed(self.0)?)
    }

    fn deserialize_u128<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_u128(parsed(self.0)?)
    }

    fn deserialize_f32<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_f32(parsed(self.0)?)
    }

    fn deserialize_f64<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_f64(parsed(self.0)?)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(self, _: &'static str, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        name: &'static str,
        choices: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        if choices.contains(&self.0) || !self.0.starts_with('{') {
            return visitor.visit_enum(Choice { name: self.0, inside: None });
        }
        Reader(&self.value()?).deserialize_enum(name, choices, visitor)
    }

    forward_to_deserialize_any! { char str string identifier ignored_any }
}
