// SPDX-License-Identifier: Apache-2.0
//! The tests of one subject, and what each says of a subject that is missing.

use std::cmp::Ordering;

use serde_json::Value;

use crate::equal::{equal, order};
use crate::pattern::Pattern;

/// A test of one subject. Each test whose name opens with `Not` is true exactly where the
/// test without it is false, and so is [`Test::IsFalsy`] where [`Test::IsTruthy`] is
/// false. [`Test::IsNotNull`] is the exception: it and [`Test::IsNull`] are both false of
/// a subject that is missing. Two tests are equal where they are of one operator and what
/// stands beside each is the same JSON, or the same pattern's text: an equality of tests,
/// and not the one equality by which a test compares values.
#[derive(Debug, Clone, PartialEq)]
pub enum Test {
    /// The subject equals the value. A missing subject is compared as null, so it equals
    /// null alone.
    Equals(Value),
    /// The subject does not equal the value.
    NotEquals(Value),
    /// The subject is there, is of the value's type, and is greater.
    GreaterThan(Comparand),
    /// The subject is there, is of the value's type, and is greater or equal.
    GreaterThanOrEqual(Comparand),
    /// The subject is there, is of the value's type, and is less.
    LessThan(Comparand),
    /// The subject is there, is of the value's type, and is less or equal.
    LessThanOrEqual(Comparand),
    /// The subject is there, and equals one of the values.
    In(Vec<Value>),
    /// The subject is not in the values.
    NotIn(Vec<Value>),
    /// The subject is a text that holds the value, a text, within it; a list that holds an
    /// item equal to the value; or an object that has the value, a text, as a key.
    Contains(Value),
    /// The subject does not contain the value.
    NotContains(Value),
    /// The subject is a text that starts with the text.
    StartsWith(String),
    /// The subject is a text that ends with the text.
    EndsWith(String),
    /// The subject is a text in which the pattern is found, anywhere.
    Matches(Pattern),
    /// The subject is there, null or not.
    Exists,
    /// The subject is missing.
    NotExists,
    /// The subject is there, and is null.
    IsNull,
    /// The subject is there, and is not null.
    IsNotNull,
    /// The subject is there, and is none of null, false, zero, an empty text, an empty
    /// list and an empty object.
    IsTruthy,
    /// The subject is not truthy.
    IsFalsy,
}

/// What a subject is ordered against: a number or a text.
#[derive(Debug, Clone, PartialEq)]
pub enum Comparand {
    /// A number.
    Number(serde_json::Number),
    /// A text.
    Text(String),
}

impl Test {
    /// Returns whether the test holds of `subject`, which is `None` where it is missing.
    #[must_use]
    pub fn holds(&self, subject: Option<&Value>) -> bool {
        match self {
            Self::Equals(value) => equals(subject, value),
            Self::NotEquals(value) => !equals(subject, value),
            Self::GreaterThan(against) => stands(subject, against, Ordering::is_gt),
            Self::GreaterThanOrEqual(against) => stands(subject, against, Ordering::is_ge),
            Self::LessThan(against) => stands(subject, against, Ordering::is_lt),
            Self::LessThanOrEqual(against) => stands(subject, against, Ordering::is_le),
            Self::In(values) => is_in(subject, values),
            Self::NotIn(values) => !is_in(subject, values),
            Self::Contains(value) => contains(subject, value),
            Self::NotContains(value) => !contains(subject, value),
            Self::StartsWith(start) => {
                text(subject).is_some_and(|text| text.starts_with(start.as_str()))
            }
            Self::EndsWith(end) => text(subject).is_some_and(|text| text.ends_with(end.as_str())),
            Self::Matches(pattern) => text(subject).is_some_and(|text| pattern.is_found_in(text)),
            Self::Exists => subject.is_some(),
            Self::NotExists => subject.is_none(),
            Self::IsNull => subject.is_some_and(Value::is_null),
            Self::IsNotNull => subject.is_some_and(|subject| !subject.is_null()),
            Self::IsTruthy => subject.is_some_and(truthy),
            Self::IsFalsy => !subject.is_some_and(truthy),
        }
    }
}

/// Returns whether `subject` equals `value`, as null where it is missing.
fn equals(subject: Option<&Value>, value: &Value) -> bool {
    equal(subject.unwrap_or(&Value::Null), value)
}

/// Returns whether `subject` is there, of the type of `against`, and stands to it as
/// `stands` asks.
fn stands(subject: Option<&Value>, against: &Comparand, stands: fn(Ordering) -> bool) -> bool {
    let against = match against {
        Comparand::Number(number) => Value::Number(number.clone()),
        Comparand::Text(text) => Value::String(text.clone()),
    };
    subject
        .and_then(|subject| order(subject, &against))
        .is_some_and(stands)
}

/// Returns whether `subject` is there and equals one of `values`.
fn is_in(subject: Option<&Value>, values: &[Value]) -> bool {
    subject.is_some_and(|subject| values.iter().any(|value| equal(subject, value)))
}

/// Returns whether `subject` contains `value`, as [`Test::Contains`] says.
fn contains(subject: Option<&Value>, value: &Value) -> bool {
    match (subject, value) {
        (Some(Value::String(text)), Value::String(part)) => text.contains(part.as_str()),
        (Some(Value::Array(items)), value) => items.iter().any(|item| equal(item, value)),
        (Some(Value::Object(fields)), Value::String(key)) => fields.contains_key(key),
        (
            None
            | Some(
                Value::Null
                | Value::Bool(_)
                | Value::Number(_)
                | Value::String(_)
                | Value::Object(_),
            ),
            _,
        ) => false,
    }
}

/// Returns `subject` where it is a text.
fn text(subject: Option<&Value>) -> Option<&str> {
    subject.and_then(Value::as_str)
}

/// Returns whether `value` is truthy: none of null, false, zero, an empty text, an empty
/// list and an empty object.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(boolean) => *boolean,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(fields) => !fields.is_empty(),
    }
}
