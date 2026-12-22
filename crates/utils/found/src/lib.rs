// SPDX-License-Identifier: Apache-2.0
//! The kind of value that was found at a position: one of JSON's six, or none at all.
//!
//! A [`Found`] knows no word of kinegraph: the six kinds are JSON's, and their words are the names that JSON Schema gives its types, with `missing` beside them. Each word is written once, by serde's derive, which writes a case's name in snake case. A kind is written as its word and read back from it, and a word that is none of the seven is refused. `Display` writes the same word, through serde, and the schema lists the seven.

use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The kind of value that stands at a position, or `missing` where no value stands, as at a key that a schema requires. It is written as its word, such as `boolean`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Found {
    /// `null`.
    Null,
    /// `true` or `false`.
    Boolean,
    /// A number, whole or not.
    Number,
    /// A string.
    String,
    /// An array.
    Array,
    /// An object.
    Object,
    /// No value at all: a key that is required and not there, or no value where the whole value is meant.
    Missing,
}

impl Found {
    /// Returns the kind of `value`.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_found::Found;
    /// use serde_json::json;
    ///
    /// assert_eq!(Found::of(&json!([1, 2])), Found::Array);
    /// assert_eq!(Found::of(&json!(1.5)).to_string(), "number");
    /// ```
    #[must_use]
    pub const fn of(value: &Value) -> Self {
        match value {
            Value::Null => Self::Null,
            Value::Bool(_) => Self::Boolean,
            Value::Number(_) => Self::Number,
            Value::String(_) => Self::String,
            Value::Array(_) => Self::Array,
            Value::Object(_) => Self::Object,
        }
    }

    /// Returns the kind of the value that stands at `at`, a JSON Pointer (RFC 6901) into `value`, or `Missing` where no value stands there. A text that is not empty and does not begin with `/` gives `Missing` too. What another text that is no pointer gives, such as one with a `~` that escapes nothing, is not stated.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_found::Found;
    /// use serde_json::json;
    ///
    /// let value = json!({"retry": {"attempts": 3}});
    /// assert_eq!(Found::at(&value, "/retry/attempts"), Found::Number);
    /// assert_eq!(Found::at(&value, "/retry/first"), Found::Missing);
    /// assert_eq!(Found::at(&value, ""), Found::Object);
    /// ```
    #[must_use]
    pub fn at(value: &Value, at: &str) -> Self {
        value.pointer(at).map_or(Self::Missing, Self::of)
    }
}

impl fmt::Display for Found {
    /// Writes the kind's word, as serde writes it.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(formatter)
    }
}
