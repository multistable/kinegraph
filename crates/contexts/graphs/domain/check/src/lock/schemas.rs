// SPDX-License-Identifier: Apache-2.0
//! What the check reads of a schema in a manifest, which it keeps as written (types §2.1): each
//! of its positions, and what a position's own keywords say of its type. A `$ref` is not
//! followed, so a position that is given its type only through one is read as saying nothing of
//! it.

use pointer::Pointer;
use serde_json::{Map, Value};

/// The keywords whose value is one schema, at a position inside the one that holds them.
const ONE: [&str; 12] = [
    "additionalProperties",
    "items",
    "additionalItems",
    "contains",
    "not",
    "if",
    "then",
    "else",
    "propertyNames",
    "unevaluatedItems",
    "unevaluatedProperties",
    "contentSchema",
];

/// The keywords whose value is an object of schemas, each by its key.
const BY_KEY: [&str; 6] = [
    "properties",
    "patternProperties",
    "$defs",
    "definitions",
    "dependentSchemas",
    "dependencies",
];

/// The keywords whose value is a list of schemas.
const LISTED: [&str; 5] = ["allOf", "anyOf", "oneOf", "prefixItems", "items"];

/// Calls `visit` with each position of `schema`, which stands at `at`, and where it stands,
/// itself first and then those inside it, in the order of their keywords.
///
/// A position is a schema that is an object; `true` and `false` hold none inside them. A value
/// of `const`, `enum`, `default` or `examples`, or of any keyword that holds no schema, is not
/// a position, though it may hold objects.
pub(super) fn positions(
    schema: &Map<String, Value>,
    at: &Pointer,
    visit: &mut impl FnMut(&Map<String, Value>, &Pointer),
) {
    visit(schema, at);
    for (keyword, value) in schema {
        let at = at.key(keyword);
        let inside: Vec<(Pointer, &Value)> = match value {
            Value::Object(_) if ONE.contains(&keyword.as_str()) => vec![(at, value)],
            Value::Object(object) if BY_KEY.contains(&keyword.as_str()) => object
                .iter()
                .map(|(key, value)| (at.key(key), value))
                .collect(),
            Value::Array(items) if LISTED.contains(&keyword.as_str()) => items
                .iter()
                .enumerate()
                .map(|(index, value)| (at.index(index), value))
                .collect(),
            Value::Null
            | Value::Bool(_)
            | Value::Number(_)
            | Value::String(_)
            | Value::Array(_)
            | Value::Object(_) => Vec::new(),
        };
        for (at, value) in inside {
            if let Some(schema) = value.as_object() {
                positions(schema, &at, visit);
            }
        }
    }
}

/// Returns the types that `position`'s own `type` names, as written; none where it names none.
fn types(position: &Map<String, Value>) -> Option<Vec<&str>> {
    match position.get("type")? {
        Value::String(name) => Some(vec![name.as_str()]),
        Value::Array(names) => Some(names.iter().filter_map(Value::as_str).collect()),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Object(_) => None,
    }
}

/// Returns whether text may fit `position`, as its own `type`, `const` and `enum` say: where
/// none of them leaves text out.
pub(super) fn takes_text(position: &Map<String, Value>) -> bool {
    let typed = types(position).is_none_or(|types| types.contains(&"string"));
    let constant = position.get("const").is_none_or(Value::is_string);
    let listed = position
        .get("enum")
        .and_then(Value::as_array)
        .is_none_or(|values| values.iter().any(Value::is_string));
    typed && constant && listed
}

/// Returns whether `position` is an object's, as its own `type` says: it names `object`, and no
/// other type.
pub(super) fn object(position: &Map<String, Value>) -> bool {
    types(position).is_some_and(|types| !types.is_empty() && types.iter().all(|name| *name == "object"))
}
