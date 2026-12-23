// SPDX-License-Identifier: Apache-2.0
//! The one equality of values, and the order of two numbers or two texts.
//!
//! No value changes its type to be compared: a boolean equals no number, and a text
//! equals no number. A number equals another of the same value however each is written,
//! so `1` equals `1.0`. Lists are equal item by item, and objects key by key, in any
//! order of their keys.

use std::cmp::Ordering;

use serde_json::{Number, Value};

/// Returns whether `one` and `other` are equal.
#[must_use]
pub fn equal(one: &Value, other: &Value) -> bool {
    match (one, other) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(one), Value::Bool(other)) => one == other,
        (Value::Number(one), Value::Number(other)) => numbers(one, other) == Some(Ordering::Equal),
        (Value::String(one), Value::String(other)) => one == other,
        (Value::Array(one), Value::Array(other)) => {
            one.len() == other.len() && one.iter().zip(other).all(|(one, other)| equal(one, other))
        }
        (Value::Object(one), Value::Object(other)) => {
            one.len() == other.len()
                && one
                    .iter()
                    .all(|(key, one)| other.get(key).is_some_and(|other| equal(one, other)))
        }
        (
            Value::Null
            | Value::Bool(_)
            | Value::Number(_)
            | Value::String(_)
            | Value::Array(_)
            | Value::Object(_),
            _,
        ) => false,
    }
}

/// Returns how `one` stands to `other`, where both are numbers or both are texts. A
/// number is compared by its value as a 64-bit float, which holds a whole number exactly
/// up to 2^53, and a text by its code points.
pub(crate) fn order(one: &Value, other: &Value) -> Option<Ordering> {
    match (one, other) {
        (Value::Number(one), Value::Number(other)) => numbers(one, other),
        (Value::String(one), Value::String(other)) => Some(one.cmp(other)),
        (
            Value::Null
            | Value::Bool(_)
            | Value::Number(_)
            | Value::String(_)
            | Value::Array(_)
            | Value::Object(_),
            _,
        ) => None,
    }
}

/// Returns how the number `one` stands to `other`.
fn numbers(one: &Number, other: &Number) -> Option<Ordering> {
    one.as_f64()?.partial_cmp(&other.as_f64()?)
}
