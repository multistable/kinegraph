// SPDX-License-Identifier: Apache-2.0
//! The library's one reader of a configuration into the type that a handler takes, which says where a configuration does not pass and what was expected there, and never the value (errors §1, worker §2).
//!
//! `serde_json`'s reader writes the value that it refuses into the text of its error, and a violation never holds the value, since a secret's value can stand where it points. So the library reads a configuration with a reader of its own over the JSON value, whose error keeps what serde expected and drops what it found, and `serde_path_to_error` says where the reader stopped. `found` is the kind of what stands there in the configuration, or `missing`.

use std::fmt;

use runs::{Found, Pointer, Violation};
use serde::de::value::{
    BorrowedStrDeserializer, MapAccessDeserializer, MapDeserializer, SeqDeserializer,
};
use serde::de::{self, DeserializeOwned, Expected, IntoDeserializer, Unexpected, Visitor};
use serde::forward_to_deserialize_any;
use serde_json::Value;
use serde_path_to_error::Segment;

/// Returns a configuration read into the type `C`, or where and how it does not pass.
pub(crate) fn read<C: DeserializeOwned>(given: &Value) -> Result<C, Violation> {
    serde_path_to_error::deserialize(Reader(given)).map_err(|error| {
        let mut at = Pointer::root();
        for segment in error.path() {
            at = match segment {
                Segment::Seq { index } => at.index(*index),
                Segment::Map { key } => at.key(key),
                Segment::Enum { variant } => at.key(variant),
                Segment::Unknown => at,
            };
        }
        let refused = error.into_inner();
        if let Some(field) = &refused.missing {
            at = at.key(field);
        }
        let found = given.pointer(at.as_str()).map_or(Found::Missing, Found::of);
        Violation {
            at,
            expected: refused.expected,
            found,
        }
    })
}

/// Why the reader refused a value: what serde expected, and the field that is missing, which the path names the object of and not the field. It never holds what was found.
#[derive(Debug)]
pub(crate) struct Refused {
    /// What was expected where the value is refused.
    expected: String,
    /// The field that is missing, or twice, where one is.
    missing: Option<String>,
}

impl Refused {
    /// Returns the refusal of what was expected, of no field.
    fn expecting(expected: String) -> Self {
        Self {
            expected,
            missing: None,
        }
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
        Self::expecting("a value that the type's own reader takes".to_owned())
    }

    fn invalid_type(_found: Unexpected<'_>, expected: &dyn Expected) -> Self {
        Self::expecting(expected.to_string())
    }

    fn invalid_value(_found: Unexpected<'_>, expected: &dyn Expected) -> Self {
        Self::expecting(expected.to_string())
    }

    fn invalid_length(_length: usize, expected: &dyn Expected) -> Self {
        Self::expecting(expected.to_string())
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
        }
    }

    fn duplicate_field(field: &'static str) -> Self {
        Self {
            expected: "the field once".to_owned(),
            missing: Some(field.to_owned()),
        }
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

/// A key of an object, given to the visitor as the text that it is.
#[derive(Clone, Copy)]
struct Key<'v>(&'v str);

impl<'de> IntoDeserializer<'de, Refused> for Key<'de> {
    type Deserializer = BorrowedStrDeserializer<'de, Refused>;

    fn into_deserializer(self) -> Self::Deserializer {
        BorrowedStrDeserializer::new(self.0)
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
                if let Some(whole) = number.as_u64() {
                    visitor.visit_u64(whole)
                } else if let Some(whole) = number.as_i64() {
                    visitor.visit_i64(whole)
                } else {
                    // A number that is no whole number of 64 bits is a double as serde_json holds it.
                    visitor.visit_f64(number.as_f64().unwrap_or(f64::NAN))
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
