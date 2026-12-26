// SPDX-License-Identifier: Apache-2.0
//! A key named twice in one object of a JSON text: the first key whose second naming comes first in the text, found by a walk of the text in its order, read as [`read_json_with`](crate::read_json_with) reads one, which stops there and reads past the rest. The JSON reader keeps the later of a key named twice, so a reader that refuses one walks the text once more for it, here.

use std::collections::BTreeSet;
use std::fmt;

use found::Found;
use pointer::Step;
use serde::de::{DeserializeSeed, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde_json::Value;

/// A key named twice in one object: the steps to it, and the kind of the value at its second naming.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Twice {
    /// The steps from the whole text's value to the key.
    pub at: Vec<Step>,
    /// The kind of the value at its second naming.
    pub found: Found,
}

/// Returns the first key of the JSON text `bytes` whose second naming in one object comes first in the text, keys being compared as they read once unescaped; none where no object names a key twice, or where the text is not read, as [`read_json_with`](crate::read_json_with) refuses it.
///
/// # Examples
///
/// ```
/// use found::Found;
/// use kinegraph_nesting::twice;
/// use pointer::{Pointer, Step};
///
/// let found = twice(br#"{"l": [{"c": 1, "c": [1]}]}"#).unwrap();
/// assert_eq!(Pointer::of(&found.at).as_str(), "/l/0/c");
/// assert_eq!(found.found, Found::Array);
/// assert_eq!(twice(br#"{"a": {"k": 1}, "b": {"k": 2}}"#), None);
/// ```
#[must_use]
pub fn twice(bytes: &[u8]) -> Option<Twice> {
    let mut steps = Vec::new();
    crate::read_json_with(bytes, Walk { steps: &mut steps })
        .ok()
        .flatten()
}

/// A walk of a JSON value in the order of its text, at the steps from the whole value to it, that stops at the first key named twice in one object and reads past the rest.
struct Walk<'s> {
    /// The steps from the whole value to the value walked.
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
