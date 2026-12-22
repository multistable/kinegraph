// SPDX-License-Identifier: Apache-2.0
//! The body of `settle` as it leaves a worker: each secret's value that the attempt was given withheld from it (worker §2, foundations L17).
//!
//! A [`Withheld`] is made by withholding alone, so what a worker sends of an attempt is one that was withheld. Every text of its `result` or its `failure`, and each key of an object among them, is read, and each value of four characters or more is found where it stands as it was given and replaced by `[withheld]`. Where values overlap in a text, all that they cover is withheld as one, and values that only touch are withheld each; what is put in is not read again. Where two keys of one object are one once withheld, the later stays, with its value. The rest of the body, the job's key and the attempt's number, is as it was. One that a text holds changed, escaped or cut, as an error's text may, is not found.
//!
//! What is withheld is not judged again: once a value was withheld, it may no longer be in its type's form, as where an error type held one, and the engine judges it, as it judges every body.

use serde::{Serialize, Serializer};
use serde_json::{Map, Value};

/// The text that stands in for a value in what leaves a worker.
const WITHHELD: &str = "[withheld]";

/// The fewest characters that a value has for withholding to find it (worker §2).
const SHORTEST: usize = 4;

/// The body of `settle` of one attempt, as it leaves the worker: each value of a secret that the attempt was given withheld from it. Only withholding makes one.
#[derive(Clone, Debug, PartialEq)]
pub struct Withheld {
    /// The body, as JSON.
    body: Map<String, Value>,
}

impl Withheld {
    /// Returns a body of `settle`, as it was written, with each of the values given withheld from its `result` or its `failure`.
    pub(crate) fn of(mut body: Map<String, Value>, values: &[String]) -> Self {
        let mut found: Vec<&str> = Vec::new();
        for value in values {
            if value.chars().count() >= SHORTEST && !found.contains(&value.as_str()) {
                found.push(value);
            }
        }
        if !found.is_empty() {
            for settled in ["result", "failure"] {
                if let Some(value) = body.get_mut(settled) {
                    *value = kept(value.take(), &found);
                }
            }
        }
        Self { body }
    }

    /// Returns the body, as JSON.
    #[must_use]
    pub const fn body(&self) -> &Map<String, Value> {
        &self.body
    }
}

impl Serialize for Withheld {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.body.serialize(serializer)
    }
}

/// Returns a value with each of the values found withheld from its texts and its keys.
fn kept(value: Value, found: &[&str]) -> Value {
    match value {
        Value::String(text) => Value::String(hidden(&text, found)),
        Value::Array(items) => {
            Value::Array(items.into_iter().map(|item| kept(item, found)).collect())
        }
        Value::Object(members) => {
            let mut object = Map::new();
            for (key, member) in members {
                object.insert(hidden(&key, found), kept(member, found));
            }
            Value::Object(object)
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => value,
    }
}

/// Returns a text with each stretch that the values found cover in it replaced by one stand-in.
///
/// Every place where a value stands in the text is found, those of one value that overlap each other too, and the places that overlap are one stretch, which is one `[withheld]`; places that only touch are a stretch each. So the order of the values does not matter, and what is put in is not read.
fn hidden(text: &str, found: &[&str]) -> String {
    let mut covered: Vec<(usize, usize)> = Vec::new();
    for value in found {
        let mut from = 0;
        while let Some(at) = text.get(from..).and_then(|rest| rest.find(value)) {
            let begins = from + at;
            covered.push((begins, begins + value.len()));
            // The next place begins after the first character of this one, so places that overlap are found.
            from = begins
                + text
                    .get(begins..)
                    .and_then(|rest| rest.chars().next())
                    .map_or(1, char::len_utf8);
        }
    }
    covered.sort_unstable();
    let mut stretches: Vec<(usize, usize)> = Vec::new();
    for (begins, ends) in covered {
        match stretches.last_mut() {
            Some((_, end)) if begins < *end => *end = (*end).max(ends),
            Some(_) | None => stretches.push((begins, ends)),
        }
    }
    let mut kept = String::with_capacity(text.len());
    let mut written = 0;
    for (begins, ends) in stretches {
        kept.push_str(text.get(written..begins).unwrap_or_default());
        kept.push_str(WITHHELD);
        written = ends;
    }
    kept.push_str(text.get(written..).unwrap_or_default());
    kept
}
