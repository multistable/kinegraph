// SPDX-License-Identifier: Apache-2.0
//! A value as it crosses Temporal (Temporal runner §10): one JSON text, in the form that Temporal's libraries call plain JSON, which they name by an encoding in what they hand beside the data. The runner writes each value in its canonical form (document §1), and reads one JSON text in which no object names a key twice and nothing nests deeper than 256 (temporal §10), so that no library of Temporal's turns a value into a type of its own on the way.

use serde_json::Value;

/// The encoding of one JSON text in plain JSON, as Temporal's libraries write it in the metadata's `encoding`: `json/plain`.
pub const JSON_PLAIN: &[u8] = b"json/plain";

/// A value as it crosses Temporal, as the runner's own plain value: the name of its encoding, the bytes of the metadata's `encoding`, empty where Temporal hands none, and its data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Encoded {
    /// The bytes of the metadata's `encoding`.
    pub encoding: Vec<u8>,
    /// The data.
    pub data: Vec<u8>,
}

/// Why what Temporal handed the runner is not read (Temporal runner §5, §10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    /// An encoding is not [`JSON_PLAIN`].
    NotPlainJson,
    /// The data is not one JSON text: [`runs::Unread::NotRead`].
    NotJson,
    /// The data nests deeper than anything read may (bounds §1): [`runs::Unread::TooDeep`].
    TooDeep,
    /// An object in the data names a key twice (Temporal runner §10), as `nesting::twice` finds one.
    KeyNamedTwice,
    /// An application failure's type is not written as an error type is (errors §2), as `graphs::ErrorType::written` reads one.
    NotAnErrorType,
    /// An application failure's one detail is not a JSON object.
    DetailNotAnObject,
    /// An application failure has more than one detail.
    DetailsPastOne,
    /// An application failure's delay before a next try is past the most that a failure's wait may be, [`runs::MOST_RETRY_AFTER`].
    WaitPastTheMost,
    /// Temporal handed no value, or more than one, where one value is read ([`one_value`]): an activity's result, or the argument or the answer of a program or of an activity.
    NotOneValue,
}

/// Returns `value` as it crosses Temporal: its canonical form (document §1), encoded as [`JSON_PLAIN`].
///
/// # Errors
///
/// [`canonical::Unwritten`] where `value` holds a number that no finite double holds.
pub fn encoded(value: &Value) -> Result<Encoded, canonical::Unwritten> {
    Ok(Encoded {
        encoding: JSON_PLAIN.to_vec(),
        data: canonical::canonical(value)?,
    })
}

/// Returns the value that `encoded` holds: one JSON text in which no object names a key twice and nothing nests deeper than 256 (temporal §10), encoded as [`JSON_PLAIN`], read as [`runs::read_json`] reads one.
///
/// # Errors
///
/// [`Unread::NotPlainJson`] where the encoding is another, [`Unread::TooDeep`] where the data nests deeper than anything read may, [`Unread::NotJson`] where the data is not one JSON text, and then [`Unread::KeyNamedTwice`] where an object in it names a key twice.
pub fn value_of(encoded: &Encoded) -> Result<Value, Unread> {
    if encoded.encoding != JSON_PLAIN {
        return Err(Unread::NotPlainJson);
    }
    let value = runs::read_json(&encoded.data).map_err(|unread| match unread {
        runs::Unread::TooDeep => Unread::TooDeep,
        runs::Unread::NotRead => Unread::NotJson,
    })?;
    match nesting::twice(&encoded.data) {
        Some(_) => Err(Unread::KeyNamedTwice),
        None => Ok(value),
    }
}

/// Returns the one value that `values` hold, as Temporal handed them where one value is read, as [`value_of`] reads it.
///
/// # Errors
///
/// [`Unread::NotOneValue`] where `values` hold none or more than one, and what [`value_of`] refuses of the one.
pub fn one_value(values: &[Encoded]) -> Result<Value, Unread> {
    match values {
        [one] => value_of(one),
        [] | [_, _, ..] => Err(Unread::NotOneValue),
    }
}
