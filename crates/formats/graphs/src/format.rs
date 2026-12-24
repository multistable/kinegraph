// SPDX-License-Identifier: Apache-2.0
//! The version of a file's format or of a protocol, which a value of it states in a field of its own (versions §1).
//!
//! A reader refuses a version that it does not know, so the version of a file's format or of a protocol is one fixed value and not any number: version 1, whose number is stated here once. [`One`] reads the number `1`, and `1.0` as the same value (types §2.6), and refuses every other value: another number, a text, a boolean, null, a list and an object. The line's `format_version` is stated and read apart, in its plain spelling alone (command line §3).
//!
//! A protocol is spoken: this build speaks the version 1 of each of its protocols, and what [`Unspoken`] says that it speaks is written from that number (versions §2). [`StatedProtocol::of`] reads the member `protocol` of an object alone, and tells three cases apart: it states the version 1, it states another whole number, or it states none.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::{Error as _, Unexpected};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Number, Value};

/// The number 1, of the version 1 of a file's format or of a protocol.
const ONE: u8 = 1;

/// The version `1` of a file's format or of a protocol, which is written as the number `1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct One;

impl Serialize for One {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(ONE)
    }
}

impl<'de> Deserialize<'de> for One {
    /// Reads the number `1`, written whole or with a zero fraction, and refuses every other value.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let number = Number::deserialize(deserializer)?;
        if is_one(&number) {
            Ok(Self)
        } else {
            Err(D::Error::invalid_value(
                Unexpected::Other("another number"),
                &"the version 1",
            ))
        }
    }
}

impl JsonSchema for One {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "One".into()
    }

    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        json_schema!({"type": "integer", "const": ONE})
    }
}

/// A protocol's version that a body states and that this build does not speak: a whole number other than 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unspoken;

impl Unspoken {
    /// Returns the versions of the protocol that this build speaks: 1 alone.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::Unspoken;
    ///
    /// assert_eq!(Unspoken.speaks(), vec![1]);
    /// ```
    #[must_use]
    pub fn speaks(self) -> Vec<u32> {
        vec![u32::from(ONE)]
    }
}

/// The protocol's version that a body states at `protocol`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatedProtocol {
    /// It states the version 1: the number `1`, written whole or with a zero fraction (types §2.6).
    One,
    /// It states a whole number other than 1.
    Unspoken(Unspoken),
    /// It states none: the member is left out, or holds what is no whole number. The body's own reader refuses it.
    Unstated,
}

impl StatedProtocol {
    /// Returns the protocol's version that `object` states at `protocol`.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::{StatedProtocol, Unspoken};
    /// use serde_json::json;
    ///
    /// let stated = |body: serde_json::Value| StatedProtocol::of(body.as_object().unwrap());
    /// assert_eq!(stated(json!({"protocol": 1.0})), StatedProtocol::One);
    /// assert_eq!(stated(json!({"protocol": 2})), StatedProtocol::Unspoken(Unspoken));
    /// assert_eq!(stated(json!({"protocol": "1"})), StatedProtocol::Unstated);
    /// ```
    #[must_use]
    pub fn of(object: &Map<String, Value>) -> Self {
        match object.get("protocol").and_then(Value::as_number) {
            Some(number) if is_one(number) => Self::One,
            Some(number) if is_whole(number) => Self::Unspoken(Unspoken),
            Some(_) | None => Self::Unstated,
        }
    }
}

/// Returns whether `number` is 1, `1.0` among its forms (types §2.6). Each JSON number is read as a double, a whole one among them, so the double alone is judged.
fn is_one(number: &Number) -> bool {
    number
        .as_f64()
        .is_some_and(|double| double.to_bits() == f64::from(ONE).to_bits())
}

/// Returns whether `number` is a whole number: a double of no fraction, as each JSON number is read as one (types §2.6).
fn is_whole(number: &Number) -> bool {
    number.as_f64().is_some_and(|double| double.fract() == 0.0)
}
