// SPDX-License-Identifier: Apache-2.0
//! A request's body, as the fifth step judges it (API §3): its media type, then its length, then that it is one JSON object that nests no deeper than its bound, and in which no object names a key twice (API §1). It serves the `POST` routes other than the door, which reads its own body (starts §4.3).
//!
//! The nesting is counted first, outside strings, by `nesting::past`, so that a body is never read deeper than its bound (bounds §1); it is then read with the JSON reader's own bound switched off, which is lower. The JSON reader keeps the later of a key named twice, so a body that it reads as an object is walked once more, in the order of its text, for the first key whose second naming comes first. What is not taken is described as a violation describes a value: where, what was expected, and the kind of value that was found, never the value (types §2.5).

use std::collections::BTreeSet;
use std::fmt;

use found::Found;
use hyper::header::HeaderValue;
use output::{MalformedDetails, MalformedFound};
use pointer::{Pointer, Step};
use serde::Deserialize as _;
use serde::de::{DeserializeSeed, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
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

/// Returns the JSON object that `bytes` hold, an empty body being an empty one, where they nest no deeper than `deepest`.
///
/// # Errors
///
/// [`MalformedDetails`] of the whole body where it nests deeper, is not JSON, or is no object. A body that nests deeper is found as its first byte that is no space says: an object, an array, or `not JSON`. Then, where an object in it names a key twice, [`MalformedDetails`] at the first key whose second naming comes first in the text, found as the value of that naming, keys being compared as they read once unescaped.
pub(crate) fn object(bytes: &[u8], deepest: usize) -> Result<Map<String, Value>, MalformedDetails> {
    if bytes.is_empty() {
        return Ok(Map::new());
    }
    if nesting::past(bytes, deepest).is_some() {
        let first = bytes
            .iter()
            .find(|byte| !matches!(byte, b' ' | b'\t' | b'\n' | b'\r'));
        let found = match first {
            Some(b'{') => MalformedFound::Kind(Found::Object),
            Some(b'[') => MalformedFound::Kind(Found::Array),
            Some(_) | None => MalformedFound::NotJson,
        };
        return Err(whole(
            &format!("a JSON object that nests no deeper than {deepest}"),
            found,
        ));
    }
    let mut reader = serde_json::Deserializer::from_slice(bytes);
    reader.disable_recursion_limit();
    let read = Value::deserialize(&mut reader).and_then(|value| reader.end().map(|()| value));
    match read {
        Ok(Value::Object(object)) => match twice(bytes) {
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
        Err(_) => Err(whole("a JSON object", MalformedFound::NotJson)),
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

/// A key named twice in one object: the steps to it, and the kind of the value at its second naming.
struct Twice {
    /// The steps from the body to the key.
    at: Vec<Step>,
    /// The kind of the value at its second naming.
    found: Found,
}

/// Returns the first key of `bytes`, a JSON object that nests no deeper than its bound, whose second naming comes first in the text; none where no object names a key twice, or where the text cannot be walked, which it can where it was read.
fn twice(bytes: &[u8]) -> Option<Twice> {
    let mut reader = serde_json::Deserializer::from_slice(bytes);
    reader.disable_recursion_limit();
    let mut steps = Vec::new();
    Walk { steps: &mut steps }
        .deserialize(&mut reader)
        .ok()
        .flatten()
}

/// A walk of a JSON value in the order of its text, at the steps from the body to it, that stops at the first key named twice in one object and reads past the rest.
struct Walk<'s> {
    /// The steps from the body to the value walked.
    steps: &'s mut Vec<Step>,
}

impl<'de> DeserializeSeed<'de> for Walk<'_> {
    type Value = Option<Twice>;

    fn deserialize<D: Deserializer<'de>>(self, reader: D) -> Result<Self::Value, D::Error> {
        reader.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Walk<'_> {
    type Value = Option<Twice>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON value")
    }

    fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
        Ok(None)
    }

    fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
        Ok(None)
    }

    fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
        Ok(None)
    }

    fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
        Ok(None)
    }

    fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> {
        Ok(None)
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E> {
        Ok(None)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Self::Value, A::Error> {
        let steps = self.steps;
        let mut index = 0;
        loop {
            steps.push(Step::Index(index));
            let item = items.next_element_seed(Walk { steps: &mut *steps })?;
            steps.pop();
            match item {
                None => return Ok(None),
                Some(None) => index += 1,
                Some(Some(found)) => {
                    while items.next_element::<IgnoredAny>()?.is_some() {}
                    return Ok(Some(found));
                }
            }
        }
    }

    fn visit_map<A: MapAccess<'de>>(self, mut members: A) -> Result<Self::Value, A::Error> {
        let steps = self.steps;
        let mut named = BTreeSet::new();
        while let Some(key) = members.next_key::<String>()? {
            if named.contains(&key) {
                let value: Value = members.next_value()?;
                let mut at = steps.clone();
                at.push(Step::Key(key));
                while members.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                return Ok(Some(Twice {
                    at,
                    found: Found::of(&value),
                }));
            }
            steps.push(Step::Key(key.clone()));
            let inner = members.next_value_seed(Walk { steps: &mut *steps })?;
            steps.pop();
            if let Some(found) = inner {
                while members.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                return Ok(Some(found));
            }
            named.insert(key);
        }
        Ok(None)
    }
}
