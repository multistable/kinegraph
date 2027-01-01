// SPDX-License-Identifier: Apache-2.0
//! The members of a JSON object that one part of a signed credential writes, each kept as its text until a check asks for it (RFC 7515 §5.2, RFC 7519 §7.2).
//!
//! What a credential's claims say may matter only once its signature is proved (principals §2.1), so reading the object reads the names of its members alone. A member whose text holds no value that is read here, such as a number past every double, and one that is named twice, fail at the check that asks for them and at no other.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::fmt;

use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use serde_json::value::RawValue;

/// The members of one JSON object, by their names.
pub(crate) struct Members(BTreeMap<String, Member>);

/// One member of an object.
enum Member {
    /// It is named once, with this text for its value.
    Once(Box<RawValue>),
    /// It is named twice or more, so that it has no one value.
    Twice,
}

/// A member has no one value that is read here.
pub(crate) struct NoOneValue;

impl Members {
    /// Returns the members of the JSON object that `bytes` write, or none where they write none.
    pub(crate) fn read(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice(bytes).ok()
    }

    /// Returns whether a member is named twice or more.
    pub(crate) fn repeat(&self) -> bool {
        (self.0.values()).any(|member| matches!(member, Member::Twice))
    }

    /// Returns whether a member is named `name`.
    pub(crate) fn hold(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    /// Returns the value of the member `name`, or none where there is none.
    ///
    /// # Errors
    ///
    /// [`NoOneValue`] where it is named twice, or its text holds no value that is read here.
    pub(crate) fn value(&self, name: &str) -> Result<Option<Value>, NoOneValue> {
        match self.0.get(name) {
            None => Ok(None),
            Some(Member::Once(text)) => serde_json::from_str(text.get())
                .map(Some)
                .map_err(|_| NoOneValue),
            Some(Member::Twice) => Err(NoOneValue),
        }
    }

    /// Returns the text that the member `name` is, or none where it is no text.
    pub(crate) fn text(&self, name: &str) -> Option<String> {
        match self.value(name).ok()?? {
            Value::String(text) => Some(text),
            Value::Null
            | Value::Bool(_)
            | Value::Number(_)
            | Value::Array(_)
            | Value::Object(_) => None,
        }
    }
}

impl<'de> Deserialize<'de> for Members {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(Reading)
    }
}

/// What reads an object's members, and finds those that are named twice.
struct Reading;

impl<'de> Visitor<'de> for Reading {
    type Value = Members;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut object: A) -> Result<Members, A::Error> {
        let mut members = BTreeMap::new();
        while let Some((name, text)) = object.next_entry::<String, Box<RawValue>>()? {
            match members.entry(name) {
                Entry::Vacant(free) => {
                    free.insert(Member::Once(text));
                }
                Entry::Occupied(mut named) => {
                    named.insert(Member::Twice);
                }
            }
        }
        Ok(Members(members))
    }
}
