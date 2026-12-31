// SPDX-License-Identifier: Apache-2.0
//! The schema of a run's input (converting §3): the old format stated that of the input's `data` alone, and this one states that of the whole input, an object of the old format's three keys, in which the old schema stands as it is written.

use output::LeftWhat;

use crate::fields::Made;
use crate::new::{New, Origin};
use crate::old::{Json, Old};
use crate::said::Said;

/// The keywords that a schema states at its root alone, or that lead out of the place where they stand, so that a schema that holds one says something else under another.
const ROOTED: [&str; 4] = ["$schema", "$id", "$ref", "$dynamicRef"];

/// Adds to `made` the `input_schema` that `old`, the document's `input_data_schema` where it states one, becomes; or `old` as it stood, said to be left, where it holds a keyword of [`ROOTED`] at any depth.
pub(super) fn input_schema(old: Option<&Old>, made: &mut Made, said: &mut Said) {
    if let Some(old) = old.filter(|old| is_rooted(old)) {
        made.leave("input_data_schema", old, LeftWhat::Field, said);
        return;
    }
    let of = |kind: &str| {
        let kind = New::text(kind, Origin::NOTHING);
        New::object(vec![("type".to_owned(), kind)], Origin::NOTHING)
    };
    let mut keys = Made::default();
    keys.put("scope", of("object"));
    keys.put("data", old.map_or_else(|| of("object"), New::stood));
    keys.put("artifacts", of("array"));
    let mut schema = Made::default();
    schema.put("type", New::text("object", Origin::NOTHING));
    schema.put("properties", keys.object(Origin::NOTHING));
    if old.is_some_and(requires) {
        let data = New::text("data", Origin::NOTHING);
        schema.put("required", New::list(vec![data], Origin::NOTHING));
    }
    schema.put(
        "additionalProperties",
        New::bare("false".to_owned(), Origin::NOTHING),
    );
    let from = old.map_or(Origin::NOTHING, Origin::of);
    made.put("input_schema", schema.object(from));
}

/// Returns whether `schema` requires a key.
fn requires(schema: &Old) -> bool {
    let required = schema.member("required").and_then(Old::items);
    required.is_some_and(|keys| !keys.is_empty())
}

/// Returns whether `old` holds a keyword of [`ROOTED`] as a key, at any depth.
fn is_rooted(old: &Old) -> bool {
    match &old.json {
        Json::Null | Json::Bool(_) | Json::Number(_) | Json::Text(_) => false,
        Json::List(items) => items.iter().any(is_rooted),
        Json::Object(members) => (members.iter())
            .any(|(key, member)| ROOTED.contains(&key.as_str()) || is_rooted(member)),
    }
}
