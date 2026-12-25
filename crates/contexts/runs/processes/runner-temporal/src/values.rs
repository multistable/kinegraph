// SPDX-License-Identifier: Apache-2.0
//! A value as it crosses Temporal (Temporal runner §10): one JSON text, in the form that Temporal's libraries call plain JSON. The runner writes each value in its canonical form (document §1), and reads any JSON, so that no library of Temporal's turns a value into a type of its own on the way.

use serde_json::Value;

/// The encoding of a payload that holds one JSON text, as Temporal's libraries write it in the payload's metadata: `json/plain`.
pub const JSON_PLAIN: &[u8] = b"json/plain";

/// A payload of Temporal's, as the runner's own plain value: the bytes of its metadata's `encoding`, empty where it has none, and its data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Payload {
    /// The bytes of the payload's metadata's `encoding`.
    pub encoding: Vec<u8>,
    /// The payload's data.
    pub data: Vec<u8>,
}

/// Why what Temporal handed the runner is not read (Temporal runner §5, §10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    /// A payload's encoding is not [`JSON_PLAIN`].
    NotPlainJson,
    /// A payload's data is not one JSON text.
    NotJson,
    /// A payload's data nests deeper than anything read may ([`runs::read_json`]).
    TooDeep,
    /// An application failure's one detail is not a JSON object.
    DetailNotAnObject,
    /// An application failure has more than one detail.
    DetailsPastOne,
    /// An application failure's delay before a next try is past the most that a wait may be, 2^53 − 1 seconds ([`runs::MOST_AGREED`]).
    WaitPastTheMost,
}

/// Returns the payload of `value`: its canonical form (document §1), encoded as [`JSON_PLAIN`].
///
/// # Errors
///
/// [`canonical::Unwritten`] where `value` holds a number that no finite double holds.
pub fn payload_of(value: &Value) -> Result<Payload, canonical::Unwritten> {
    Ok(Payload {
        encoding: JSON_PLAIN.to_vec(),
        data: canonical::canonical(value)?,
    })
}

/// Returns the value that `payload` holds: any JSON text, encoded as [`JSON_PLAIN`], read as [`runs::read_json`] reads one.
///
/// # Errors
///
/// [`Unread::NotPlainJson`] where the payload's encoding is another, [`Unread::TooDeep`] where its data nests deeper than anything read may, and [`Unread::NotJson`] where its data is not one JSON text.
pub fn value_of(payload: &Payload) -> Result<Value, Unread> {
    if payload.encoding != JSON_PLAIN {
        return Err(Unread::NotPlainJson);
    }
    runs::read_json(&payload.data).map_err(|unread| match unread {
        runs::Unread::TooDeep => Unread::TooDeep,
        runs::Unread::NotRead => Unread::NotJson,
    })
}
