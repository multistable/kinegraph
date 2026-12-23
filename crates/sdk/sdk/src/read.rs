// SPDX-License-Identifier: Apache-2.0
//! The library's one reader of a configuration into the type that a handler takes, which says where a configuration does not pass and what was expected there, and never the value (errors §1, worker §2).
//!
//! `serde_json`'s reader writes the value that it refuses into the text of its error, and a violation never holds the value, since a secret's value can stand where it points. So the library reads a configuration with a reader of its own over the JSON value, whose error keeps what serde expected, where `read/said.rs` finds it in serde's own words, and drops what it found, and `serde_path_to_error` says where the reader stopped. `found` is the kind of what stands there in the configuration, or `missing`.
//!
//! The reader reads as `serde_json`'s does, with one difference: a number with no fraction is read as the whole number, where it stands within the range of a whole number of 64 bits, with a sign or with none, since `1` and `1.0` are the same value (types §2.6). A key of an object is read as `serde_json` reads one: a number by JSON's grammar of a number, with nothing around it, a boolean, a newtype over either, an option of either or a variant's name from its text; a key read as a number is held to that grammar alone, so `1.0` is no key of a whole number.
//!
//! A violation names a place and says what is true of it: a place that the value has, or, for a missing field, the key that is not there, as the engine's violation does. Where an enum's value is a text, the violation stands at the enum's place, not at a variant's. Where serde reads a value out of what it first took whole, as it does for a flattened struct and for an enum that is internally tagged, adjacently tagged or untagged, the place of a fault inside is not to be had: the violation stands at the place that the reader reached, `found` is the kind of the value there, and `expected` says that what it names was expected at a place inside it. That is told where the kind of value that serde refused is not the kind at the place reached; where the two are one kind, as an object inside an object, the violation reads as one of that place. A field that is missing inside such a value is named as a field of the place that the reader reached, whichever object inside lacks it: telling the two apart would need each struct's fields kept, and a library that holds a configuration to its kind's schema places such a fault there.

use std::fmt;

use runs::{Found, Pointer, Violation};
use serde::de::value::{
    BorrowedStrDeserializer, MapAccessDeserializer, MapDeserializer, SeqDeserializer,
};
use serde::de::{self, DeserializeOwned, Expected, IntoDeserializer, Unexpected, Visitor};
use serde::forward_to_deserialize_any;
use serde_json::Value;
use serde_path_to_error::Segment;

use said::{OWN_READER, said};

mod said;
#[cfg(test)]
mod tests;

/// Returns a configuration read into the type `C`, or where and how it does not pass.
pub(crate) fn read<C: DeserializeOwned>(given: &Value) -> Result<C, Violation> {
    serde_path_to_error::deserialize(Reader(given)).map_err(|error| {
        let mut at = Pointer::root();
        for segment in error.path() {
            at = stepped(given, at, segment);
        }
        let refused = error.into_inner();
        if let Some(field) = &refused.missing {
            at = at.key(field);
        }
        let found = Found::at(given, at.as_str());
        let expected = match refused.unexpected {
            Some(unexpected) if unexpected != found => {
                format!("{}, at a place inside this one", refused.expected)
            }
            Some(_) | None => refused.expected,
        };
        Violation {
            at,
            expected,
            found,
        }
    })
}

/// Returns the place that a segment of serde's path steps to from `at`: a variant's place only where the enum's value is an object, which holds the variant's name as its key.
fn stepped(given: &Value, at: Pointer, segment: &Segment) -> Pointer {
    match segment {
        Segment::Seq { index } => at.index(*index),
        Segment::Map { key } => at.key(key),
        Segment::Enum { variant } => match given.pointer(at.as_str()) {
            Some(Value::Object(_)) => at.key(variant),
            Some(_) | None => at,
        },
        Segment::Unknown => at,
    }
}

/// Why the reader refused a value: what serde expected, the field that is missing, which the path names the object of and not the field, and the kind of value that serde refused, where it said one. It never holds what was found.
#[derive(Debug)]
pub(crate) struct Refused {
    /// What was expected where the value is refused.
    expected: String,
    /// The field that is missing, or twice, where one is.
    missing: Option<String>,
    /// The kind of value that serde refused, where it said one.
    unexpected: Option<Found>,
}

impl Refused {
    /// Returns the refusal of what was expected, of no field and of no kind of value said.
    fn expecting(expected: String) -> Self {
        Self {
            expected,
            missing: None,
            unexpected: None,
        }
    }

    /// Returns the refusal of what was expected, where serde refused a value of the kind given.
    fn refusing(unexpected: &Unexpected<'_>, expected: &dyn Expected) -> Self {
        Self {
            unexpected: kind_of(unexpected),
            ..Self::expecting(said(expected))
        }
    }
}

/// Returns the kind of value of what serde refused, keeping none of it, or none where serde says no kind of JSON's.
const fn kind_of(unexpected: &Unexpected<'_>) -> Option<Found> {
    match unexpected {
        Unexpected::Bool(_) => Some(Found::Boolean),
        Unexpected::Unsigned(_) | Unexpected::Signed(_) | Unexpected::Float(_) => {
            Some(Found::Number)
        }
        Unexpected::Char(_) | Unexpected::Str(_) => Some(Found::String),
        Unexpected::Unit => Some(Found::Null),
        Unexpected::Seq => Some(Found::Array),
        Unexpected::Map => Some(Found::Object),
        Unexpected::Bytes(_)
        | Unexpected::Option
        | Unexpected::NewtypeStruct
        | Unexpected::Enum
        | Unexpected::UnitVariant
        | Unexpected::NewtypeVariant
        | Unexpected::TupleVariant
        | Unexpected::StructVariant
        | Unexpected::Other(_) => None,
    }
}

/// Returns names as the refusals list them: each in backticks, joined by commas.
fn listed(names: &[&str]) -> String {
    let quoted: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    quoted.join(", ")
}

impl fmt::Display for Refused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.expected)
    }
}

impl std::error::Error for Refused {}

impl de::Error for Refused {
    /// Keeps no text of the message, which a reader written by hand may have put the value in.
    fn custom<T: fmt::Display>(_message: T) -> Self {
        Self::expecting(OWN_READER.to_owned())
    }

    /// Keeps the kind of what was found, and none of it.
    fn invalid_type(found: Unexpected<'_>, expected: &dyn Expected) -> Self {
        Self::refusing(&found, expected)
    }

    /// Keeps the kind of what was found, and none of it.
    fn invalid_value(found: Unexpected<'_>, expected: &dyn Expected) -> Self {
        Self::refusing(&found, expected)
    }

    fn invalid_length(_length: usize, expected: &dyn Expected) -> Self {
        Self::expecting(said(expected))
    }

    fn unknown_variant(_variant: &str, expected: &'static [&'static str]) -> Self {
        Self::expecting(format!("one of the variants {}", listed(expected)))
    }

    /// Keeps the fields that the type knows. The path already names the key that it does not.
    fn unknown_field(_field: &str, expected: &'static [&'static str]) -> Self {
        if expected.is_empty() {
            Self::expecting("no field".to_owned())
        } else {
            Self::expecting(format!("one of the fields {}", listed(expected)))
        }
    }

    fn missing_field(field: &'static str) -> Self {
        Self {
            expected: "a value, which the field requires".to_owned(),
            missing: Some(field.to_owned()),
            unexpected: None,
        }
    }

    fn duplicate_field(field: &'static str) -> Self {
        Self {
            expected: "the field once".to_owned(),
            missing: Some(field.to_owned()),
            unexpected: None,
        }
    }
}

/// A whole number that a double is exactly.
enum Whole {
    /// One of no sign.
    Unsigned(u64),
    /// One below zero.
    Signed(i64),
}

/// The first double past the whole numbers of 64 bits of no sign, 2 to the 64th.
const PAST_UNSIGNED: f64 = 18_446_744_073_709_551_616.0;

/// The least whole number of 64 bits with a sign, -2 to the 63rd, as a double.
const LEAST_SIGNED: f64 = -9_223_372_036_854_775_808.0;

/// Returns the whole number of 64 bits that a double is, where it has no fraction and stands within the range of a whole number of 64 bits, with a sign or with none, so that `1.0` is read as `1` (types §2.6).
///
/// It reads a double past 2^53 too: one with no fraction is a whole number however large, as `1e19` is, and where the text that it was read from named another, the double had already rounded it, since a whole number is exact up to 2^53 alone (types §2.6), so the number read is the double's.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the double has no fraction and stands within the type's range, so the cast is exact"
)]
fn whole_number_of(double: f64) -> Option<Whole> {
    if double.fract() != 0.0 || !double.is_finite() {
        None
    } else if (0.0..PAST_UNSIGNED).contains(&double) {
        Some(Whole::Unsigned(double as u64))
    } else if (LEAST_SIGNED..0.0).contains(&double) {
        Some(Whole::Signed(double as i64))
    } else {
        None
    }
}

/// The reader of a JSON value, which gives each of its forms to the visitor as `serde_json`'s reader does.
#[derive(Clone, Copy)]
struct Reader<'v>(&'v Value);

impl<'de> IntoDeserializer<'de, Refused> for Reader<'de> {
    type Deserializer = Self;

    fn into_deserializer(self) -> Self {
        self
    }
}

/// A key of an object, which is read as `serde_json` reads one: a number or a boolean parsed from its text, an option of it, a newtype over it or a variant's name, and every other form as the text that it is.
#[derive(Clone, Copy)]
struct Key<'v>(&'v str);

impl<'de> IntoDeserializer<'de, Refused> for Key<'de> {
    type Deserializer = Self;

    fn into_deserializer(self) -> Self {
        self
    }
}

impl Key<'_> {
    /// Returns the number that the key's text is, read as `serde_json` reads a key as a number: a text that opens with a digit or `-`, read by `serde_json`'s own reader of a number, with nothing after the number. Else it gives the refusal of its text as what the visitor expected, keeping none of it.
    fn parsed<N: DeserializeOwned>(self, expected: &dyn Expected) -> Result<N, Refused> {
        let refused = || de::Error::invalid_type(Unexpected::Str(self.0), expected);
        if !self
            .0
            .starts_with(|first: char| first.is_ascii_digit() || first == '-')
        {
            return Err(refused());
        }
        let mut numbers = serde_json::Deserializer::from_str(self.0).into_iter::<N>();
        match numbers.next() {
            Some(Ok(number)) if numbers.byte_offset() == self.0.len() => Ok(number),
            Some(_) | None => Err(refused()),
        }
    }
}

/// Writes the readers of a key as a number of each type, each parsing the key's text.
macro_rules! numbers {
    ($($read:ident $visit:ident $type:ty),* $(,)?) => {
        $(
            fn $read<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Refused> {
                let number: $type = self.parsed(&visitor)?;
                visitor.$visit(number)
            }
        )*
    };
}

impl<'de> de::Deserializer<'de> for Key<'de> {
    type Error = Refused;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Refused> {
        visitor.visit_borrowed_str(self.0)
    }

    fn deserialize_bool<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Refused> {
        match self.0 {
            "true" => visitor.visit_bool(true),
            "false" => visitor.visit_bool(false),
            _ => Err(de::Error::invalid_type(Unexpected::Str(self.0), &visitor)),
        }
    }

    numbers! {
        deserialize_i8 visit_i8 i8,
        deserialize_i16 visit_i16 i16,
        deserialize_i32 visit_i32 i32,
        deserialize_i64 visit_i64 i64,
        deserialize_i128 visit_i128 i128,
        deserialize_u8 visit_u8 u8,
        deserialize_u16 visit_u16 u16,
        deserialize_u32 visit_u32 u32,
        deserialize_u64 visit_u64 u64,
        deserialize_u128 visit_u128 u128,
        deserialize_f32 visit_f32 f32,
        deserialize_f64 visit_f64 f64,
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Refused> {
        visitor.visit_some(self)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value, Refused> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Refused> {
        visitor.visit_enum(BorrowedStrDeserializer::<Refused>::new(self.0))
    }

    forward_to_deserialize_any! {
        char str string bytes byte_buf unit unit_struct seq tuple tuple_struct map struct
        identifier ignored_any
    }
}

/// Returns an object's members, each as the reader gives it.
fn members(
    members: &serde_json::Map<String, Value>,
) -> MapDeserializer<'_, impl Iterator<Item = (Key<'_>, Reader<'_>)>, Refused> {
    MapDeserializer::new(
        members
            .iter()
            .map(|(key, value)| (Key(key.as_str()), Reader(value))),
    )
}

impl<'de> de::Deserializer<'de> for Reader<'de> {
    type Error = Refused;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Refused> {
        match self.0 {
            Value::Null => visitor.visit_unit(),
            Value::Bool(boolean) => visitor.visit_bool(*boolean),
            Value::Number(number) => {
                // A number that is no whole number of 64 bits is a double as serde_json holds it.
                let double = || number.as_f64().unwrap_or(f64::NAN);
                match (number.as_u64(), number.as_i64()) {
                    (Some(whole), _) => visitor.visit_u64(whole),
                    (None, Some(whole)) => visitor.visit_i64(whole),
                    (None, None) => match whole_number_of(double()) {
                        Some(Whole::Unsigned(whole)) => visitor.visit_u64(whole),
                        Some(Whole::Signed(whole)) => visitor.visit_i64(whole),
                        None => visitor.visit_f64(double()),
                    },
                }
            }
            Value::String(text) => visitor.visit_borrowed_str(text),
            Value::Array(items) => {
                let mut seq = SeqDeserializer::new(items.iter().map(Reader));
                let read = visitor.visit_seq(&mut seq)?;
                seq.end()?;
                Ok(read)
            }
            Value::Object(object) => {
                let mut map = members(object);
                let read = visitor.visit_map(&mut map)?;
                map.end()?;
                Ok(read)
            }
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Refused> {
        match self.0 {
            Value::Null => visitor.visit_none(),
            Value::Bool(_)
            | Value::Number(_)
            | Value::String(_)
            | Value::Array(_)
            | Value::Object(_) => visitor.visit_some(self),
        }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value, Refused> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Refused> {
        match self.0 {
            Value::String(variant) => {
                visitor.visit_enum(BorrowedStrDeserializer::<Refused>::new(variant))
            }
            Value::Object(object) if object.len() == 1 => {
                visitor.visit_enum(MapAccessDeserializer::new(members(object)))
            }
            Value::Object(_) => Err(de::Error::invalid_value(
                Unexpected::Map,
                &"a map of one key, the variant",
            )),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_) => Err(
                de::Error::invalid_type(Unexpected::Other("value"), &"a text or a map of one key"),
            ),
        }
    }

    fn deserialize_ignored_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Refused> {
        visitor.visit_unit()
    }

    forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf unit unit_struct seq tuple tuple_struct map struct identifier
    }
}
