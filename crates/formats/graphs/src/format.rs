// SPDX-License-Identifier: Apache-2.0
//! The version of a format or of a protocol, which a value of it states in a field of its own (versions §1).
//!
//! A reader refuses a version that it does not know, so the version is one fixed value and not any number: version 1. It is the one version that this build speaks, stated here once, and what [`Unspoken`] says is spoken is written from it.
//!
//! [`One`] reads the number `1`, and `1.0` as the same value (types §2.6), and refuses every other value: another number, a text, a boolean, null, a list and an object. [`StatedVersion`] reads the version that an object states at one member before anything else of it is read, and tells three cases apart: it states version 1, it states another whole number, or it states none.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::{Error as _, Unexpected};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Number, Value};

/// The number of the one version that this build speaks.
const SPOKEN: u8 = 1;

/// The version `1` of a format or of a protocol, which is written as the number `1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct One;

impl Serialize for One {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(SPOKEN)
    }
}

impl<'de> Deserialize<'de> for One {
    /// Reads the number `1`, written whole or with a zero fraction, and refuses every other value.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let number = Number::deserialize(deserializer)?;
        if is_spoken(&number) {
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
        json_schema!({"type": "integer", "const": SPOKEN})
    }
}

/// A version that an object states and that this build does not speak: a whole number other than 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unspoken;

impl Unspoken {
    /// Returns the versions that this build speaks: 1 alone.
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
        vec![u32::from(SPOKEN)]
    }
}

/// The version that an object states at one member, read before anything else of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatedVersion {
    /// It states version 1: the number `1`, written whole or with a zero fraction (types §2.6).
    One,
    /// It states a whole number other than 1.
    Unspoken(Unspoken),
    /// It states none: the member is left out, or holds what is no whole number. What the object's own reader refuses of it, it refuses at that member.
    Unstated,
}

impl StatedVersion {
    /// Returns the version that `object` states at `member`.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::{StatedVersion, Unspoken};
    /// use serde_json::json;
    ///
    /// let stated = |body: serde_json::Value| {
    ///     StatedVersion::of(body.as_object().unwrap(), "protocol")
    /// };
    /// assert_eq!(stated(json!({"protocol": 1.0})), StatedVersion::One);
    /// assert_eq!(stated(json!({"protocol": 2})), StatedVersion::Unspoken(Unspoken));
    /// assert_eq!(stated(json!({"protocol": "1"})), StatedVersion::Unstated);
    /// ```
    #[must_use]
    pub fn of(object: &Map<String, Value>, member: &str) -> Self {
        match object.get(member).and_then(Value::as_number) {
            Some(number) if is_spoken(number) => Self::One,
            Some(number) if is_whole(number) => Self::Unspoken(Unspoken),
            Some(_) | None => Self::Unstated,
        }
    }
}

/// Returns whether `number` is the version that this build speaks, `1.0` among its forms (types §2.6).
fn is_spoken(number: &Number) -> bool {
    number.as_u64() == Some(u64::from(SPOKEN))
        || number
            .as_f64()
            .is_some_and(|double| double.to_bits() == f64::from(SPOKEN).to_bits())
}

/// Returns whether `number` is a whole number: one written whole, or a double of no fraction (types §2.6).
fn is_whole(number: &Number) -> bool {
    number.is_u64()
        || number.is_i64()
        || number.as_f64().is_some_and(|double| double.fract() == 0.0)
}
