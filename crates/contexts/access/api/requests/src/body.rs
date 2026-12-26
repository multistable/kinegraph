// SPDX-License-Identifier: Apache-2.0
//! A request's body, as the fifth step judges it (API §3): its media type, then its length, then that it is one JSON object that nests no deeper than its bound, and in which no object names a key twice (API §1). It serves the `POST` routes other than the door, which reads its own body (starts §4.3).
//!
//! It is read by `nesting::read_json`, within its bound (bounds §1). The JSON reader keeps the later of a key named twice, so a body that it reads as an object is walked once more, by `nesting::twice`, for the first key whose second naming comes first. What is not taken is described as a violation describes a value: where, what was expected, and the kind of value that was found, never the value (types §2.5).

use found::Found;
use hyper::header::HeaderValue;
use nesting::{Twice, Unread};
use output::{MalformedDetails, MalformedFound};
use pointer::Pointer;
use serde_json::{Map, Value};

/// Returns whether a request whose `Content-Type` is `header`, where it has one, names JSON: `application/json`, or a type that ends in `+json`. One that names none is read as JSON.
pub(crate) fn names_json(header: Option<&HeaderValue>) -> bool {
    let Some(header) = header else {
        return true;
    };
    let Ok(text) = header.to_str() else {
        return false;
    };
    let essence = text
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    essence == "application/json" || (essence.contains('/') && essence.ends_with("+json"))
}

/// Returns the JSON object that `bytes` hold, an empty body being an empty one, where they nest no deeper than [`nesting::DEEPEST`].
///
/// # Errors
///
/// [`MalformedDetails`] of the whole body where it nests deeper, is not JSON, or is no object. A body that nests deeper is found as its first byte that is no space says: an object, an array, or `not JSON`. Then, where an object in it names a key twice, [`MalformedDetails`] at the first key whose second naming comes first in the text, found as the value of that naming, keys being compared as they read once unescaped.
pub(crate) fn object(bytes: &[u8]) -> Result<Map<String, Value>, MalformedDetails> {
    if bytes.is_empty() {
        return Ok(Map::new());
    }
    match nesting::read_json::<Value>(bytes) {
        Ok(Value::Object(object)) => match nesting::twice(bytes) {
            Some(Twice { at, found }) => Err(MalformedDetails {
                at: Pointer::of(&at),
                expected: "a key that its object names once".to_owned(),
                found: MalformedFound::Kind(found),
            }),
            None => Ok(object),
        },
        Ok(other) => Err(whole(
            "a JSON object",
            MalformedFound::Kind(Found::of(&other)),
        )),
        Err(Unread::TooDeep) => Err(whole(
            &format!(
                "a JSON object that nests no deeper than {}",
                nesting::DEEPEST
            ),
            opened(bytes),
        )),
        Err(Unread::NotRead) => Err(whole("a JSON object", MalformedFound::NotJson)),
    }
}

/// Returns what a body that nests deeper than its bound is found as, by its first byte that is no space: an object, an array, or no JSON.
fn opened(bytes: &[u8]) -> MalformedFound {
    let first = bytes
        .iter()
        .find(|byte| !matches!(byte, b' ' | b'\t' | b'\n' | b'\r'));
    match first {
        Some(b'{') => MalformedFound::Kind(Found::Object),
        Some(b'[') => MalformedFound::Kind(Found::Array),
        Some(_) | None => MalformedFound::NotJson,
    }
}

/// Returns the details of a body that is not taken as a whole.
fn whole(expected: &str, found: MalformedFound) -> MalformedDetails {
    MalformedDetails {
        at: Pointer::root(),
        expected: expected.to_owned(),
        found,
    }
}
