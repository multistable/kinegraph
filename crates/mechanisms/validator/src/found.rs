// SPDX-License-Identifier: Apache-2.0
//! The kind of value that a keyword found where it does not hold: one of JSON's six, or none.

use serde_json::Value;

/// The kind of value that stands where a keyword does not hold, or `Missing` where no value
/// stands, as at a key that `required` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    /// No value at all: a key that is not there.
    Missing,
}

impl Found {
    /// Returns the kind of `value`.
    pub(crate) const fn of(value: &Value) -> Self {
        match value {
            Value::Null => Self::Null,
            Value::Bool(_) => Self::Boolean,
            Value::Number(_) => Self::Number,
            Value::String(_) => Self::String,
            Value::Array(_) => Self::Array,
            Value::Object(_) => Self::Object,
        }
    }
}
