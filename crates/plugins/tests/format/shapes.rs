use std::collections::BTreeMap;

use serde::de::value::{Error, U32Deserializer};
use serde::de::{DeserializeSeed, Deserializer, EnumAccess, IntoDeserializer, MapAccess, SeqAccess, VariantAccess, Visitor};
use serde::forward_to_deserialize_any;

/// A choice of an enum: what it has inside, and whether everything inside has been seen.
#[derive(Debug, Clone, Default)]
struct Variant {
    inside: String,
    is_seen: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct Whole(String);

/// Finds out the shape of the types by reading invented values, one choice of each enum at a time until all have been seen.
#[derive(Debug, Default)]
pub struct Shapes {
    structs: BTreeMap<&'static str, Whole>,
    enums: BTreeMap<&'static str, (&'static [&'static str], Vec<Variant>)>,
    open: Vec<&'static str>,
}

impl Shapes {
    pub fn of<T: serde::de::DeserializeOwned>(&mut self) -> String {
        loop {
            let (mut shape, mut is_missing) = (String::new(), false);
            T::deserialize(Reader { shapes: self, shape: &mut shape, is_missing: &mut is_missing })
                .unwrap_or_else(|error| panic!("an invented value is not understood: {error} after `{shape}`"));
            if !is_missing {
                return shape;
            }
        }
    }

    /// Every type, one line for each struct and for each choice of an enum.
    pub fn lines(&self) -> Vec<String> {
        let structs = self.structs.iter().map(|(name, Whole(inside))| format!("{name}{inside}"));
        let choices = self.enums.iter().flat_map(|(name, (names, variants))| {
            names.iter().zip(variants).enumerate().map(move |(at, (choice, variant))| format!("{name}[{at}] {choice}{}", variant.inside))
        });
        structs.chain(choices).collect()
    }
}

struct Reader<'a> {
    shapes: &'a mut Shapes,
    shape: &'a mut String,
    is_missing: &'a mut bool,
}

impl Reader<'_> {
    fn again(&mut self) -> Reader<'_> {
        Reader { shapes: self.shapes, shape: self.shape, is_missing: self.is_missing }
    }

    /// Reads something with a name and keeps apart what it has inside.
    fn whole<R>(self, name: &'static str, read: impl FnOnce(Reader) -> Result<R, Error>) -> Result<R, Error> {
        self.shape.push_str(name);
        let mut inside = String::new();
        let value = read(Reader { shapes: self.shapes, shape: &mut inside, is_missing: self.is_missing })?;
        let inside = Whole(inside);
        let known = self.shapes.structs.entry(name).or_insert_with(|| inside.clone());
        assert_eq!(*known, inside, "there are two types called {name}");
        Ok(value)
    }
}

/// The fields of a struct or the parts of a tuple, in order.
struct Parts<'a> {
    reader: Reader<'a>,
    names: Option<&'static [&'static str]>,
    at: usize,
    count: usize,
}

impl<'de> SeqAccess<'de> for Parts<'_> {
    type Error = Error;

    fn next_element_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>, Error> {
        if self.at == self.count {
            return Ok(None);
        }
        if self.at > 0 {
            self.reader.shape.push_str(", ");
        }
        if let Some(names) = self.names {
            self.reader.shape.push_str(names[self.at]);
            self.reader.shape.push_str(": ");
        }
        self.at += 1;
        seed.deserialize(self.reader.again()).map(Some)
    }
}

impl<'de> MapAccess<'de> for Parts<'_> {
    type Error = Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>, Error> {
        self.next_element_seed(seed)
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, Error> {
        self.reader.shape.push_str(": ");
        seed.deserialize(self.reader.again())
    }
}

fn parts<'de, V: Visitor<'de>>(reader: Reader, ends: [&str; 2], count: usize, visitor: V) -> Result<V::Value, Error> {
    let Reader { shapes, shape, is_missing } = reader;
    shape.push_str(ends[0]);
    let value = visitor.visit_seq(Parts { reader: Reader { shapes, shape, is_missing }, names: None, at: 0, count })?;
    shape.push_str(ends[1]);
    Ok(value)
}

fn fields<'de, V: Visitor<'de>>(reader: Reader, names: &'static [&'static str], visitor: V) -> Result<V::Value, Error> {
    let Reader { shapes, shape, is_missing } = reader;
    shape.push_str(" { ");
    let reader = Reader { shapes, shape, is_missing };
    let value = visitor.visit_seq(Parts { reader, names: Some(names), at: 0, count: names.len() })?;
    shape.push_str(" }");
    Ok(value)
}

struct Chosen<'a> {
    at: u32,
    reader: Reader<'a>,
}

impl<'de, 'a> EnumAccess<'de> for Chosen<'a> {
    type Error = Error;
    type Variant = Reader<'a>;

    fn variant_seed<S: DeserializeSeed<'de>>(self, seed: S) -> Result<(S::Value, Reader<'a>), Error> {
        let at: U32Deserializer<Error> = self.at.into_deserializer();
        Ok((seed.deserialize(at)?, self.reader))
    }
}

impl<'de> VariantAccess<'de> for Reader<'_> {
    type Error = Error;

    fn unit_variant(self) -> Result<(), Error> {
        Ok(())
    }

    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value, Error> {
        let Self { shapes, shape, is_missing } = self;
        shape.push('(');
        let value = seed.deserialize(Reader { shapes, shape, is_missing })?;
        shape.push(')');
        Ok(value)
    }

    fn tuple_variant<V: Visitor<'de>>(self, count: usize, visitor: V) -> Result<V::Value, Error> {
        parts(self, ["(", ")"], count, visitor)
    }

    fn struct_variant<V: Visitor<'de>>(self, names: &'static [&'static str], visitor: V) -> Result<V::Value, Error> {
        fields(self, names, visitor)
    }
}

macro_rules! plain {
    ($($method:ident $visit:ident $shape:literal $value:expr;)*) => {
        $(fn $method<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
            self.shape.push_str($shape);
            visitor.$visit($value)
        })*
    };
}

impl<'de> Deserializer<'de> for Reader<'_> {
    type Error = Error;

    fn is_human_readable(&self) -> bool {
        false
    }

    plain! {
        deserialize_bool visit_bool "bool" false;
        deserialize_i8 visit_i8 "i8" 0;
        deserialize_i16 visit_i16 "i16" 0;
        deserialize_i32 visit_i32 "i32" 0;
        deserialize_i64 visit_i64 "i64" 0;
        deserialize_u8 visit_u8 "u8" 0;
        deserialize_u16 visit_u16 "u16" 0;
        deserialize_u32 visit_u32 "u32" 0;
        deserialize_u64 visit_u64 "u64" 0;
        deserialize_f32 visit_f32 "f32" 0.0;
        deserialize_f64 visit_f64 "f64" 0.0;
        deserialize_char visit_char "char" 'a';
        deserialize_str visit_str "text" "";
        deserialize_string visit_str "text" "";
        deserialize_bytes visit_bytes "bytes" &[];
        deserialize_byte_buf visit_bytes "bytes" &[];
    }

    fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Error> {
        panic!("a type that travels says what it is, after `{}`", self.shape)
    }

    fn deserialize_unit<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        self.shape.push_str("()");
        visitor.visit_unit()
    }

    fn deserialize_unit_struct<V: Visitor<'de>>(self, name: &'static str, visitor: V) -> Result<V::Value, Error> {
        self.whole(name, |_| visitor.visit_unit())
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(self, name: &'static str, visitor: V) -> Result<V::Value, Error> {
        self.whole(name, |reader| {
            let Reader { shapes, shape, is_missing } = reader;
            shape.push('(');
            let value = visitor.visit_newtype_struct(Reader { shapes, shape, is_missing })?;
            shape.push(')');
            Ok(value)
        })
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        self.shape.push('?');
        visitor.visit_some(self)
    }

    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        parts(self, ["[", "]"], 1, visitor)
    }

    fn deserialize_tuple<V: Visitor<'de>>(self, count: usize, visitor: V) -> Result<V::Value, Error> {
        parts(self, ["(", ")"], count, visitor)
    }

    fn deserialize_tuple_struct<V: Visitor<'de>>(self, name: &'static str, count: usize, visitor: V) -> Result<V::Value, Error> {
        self.whole(name, |reader| parts(reader, ["(", ")"], count, visitor))
    }

    fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        let Self { shapes, shape, is_missing } = self;
        shape.push('{');
        let value = visitor.visit_map(Parts { reader: Reader { shapes, shape, is_missing }, names: None, at: 0, count: 1 })?;
        shape.push('}');
        Ok(value)
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        name: &'static str,
        names: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        self.whole(name, |reader| fields(reader, names, visitor))
    }

    fn deserialize_enum<V: Visitor<'de>>(self, name: &'static str, names: &'static [&'static str], visitor: V) -> Result<V::Value, Error> {
        let Self { shapes, shape, is_missing } = self;
        shape.push_str(name);
        let (known, variants) = shapes.enums.entry(name).or_insert_with(|| (names, vec![Variant::default(); names.len()]));
        assert_eq!(*known, names, "there are two enums called {name}");
        let is_inside_itself = shapes.open.contains(&name);
        let at = if is_inside_itself { 0 } else { variants.iter().position(|variant| !variant.is_seen).unwrap_or(0) };
        let (mut inside, mut has_more) = (String::new(), false);
        shapes.open.push(name);
        let reader = Reader { shapes, shape: &mut inside, is_missing: &mut has_more };
        let value = visitor.visit_enum(Chosen { at: at as u32, reader })?;
        shapes.open.pop();
        if !is_inside_itself {
            let (_, variants) = shapes.enums.get_mut(name).expect("it was added before it was read");
            variants[at] = Variant { inside, is_seen: !has_more };
            *is_missing |= variants.iter().any(|variant| !variant.is_seen);
        }
        Ok(value)
    }

    forward_to_deserialize_any! { i128 u128 identifier ignored_any }
}
