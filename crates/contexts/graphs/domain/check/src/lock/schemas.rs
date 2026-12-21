// SPDX-License-Identifier: Apache-2.0
//! What the check reads of a schema in a manifest (types §2.1): each of its positions, and what
//! a position's own `type`, `const` and `enum` say of its type. Of the language of types, this
//! build reads no `$ref` or `$dynamicRef`, which give a position its type from elsewhere, and no
//! `anyOf` or `oneOf`, which say a type or null and a tagged union; so a position whose type is
//! read and that holds one is refused as not checked, never read as saying nothing of its type.
//! A keyword outside that language, as `allOf`, `not` or `if`, is the run's to judge.

use pointer::Pointer;
use serde_json::{Map, Value};

use crate::findings::Findings;

/// What `x-takes` says that a position takes (manifest §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Takes {
    /// A literal or an expression.
    Expression,
    /// A literal, a template or an expression.
    Template,
    /// The read of a secret, alone.
    Secret,
}

/// What `x-takes` says, by name.
pub(crate) const TAKES: [(&str, Takes); 3] = [
    ("expression", Takes::Expression),
    ("template", Takes::Template),
    ("secret", Takes::Secret),
];

/// The keywords of the language of types that this build does not read: two that give a
/// position a type from elsewhere, and two that give it of its branches.
const UNREAD: [&str; 4] = ["$ref", "$dynamicRef", "anyOf", "oneOf"];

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
pub(crate) fn positions(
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

/// Returns `schema` with each position for which `replace` gives a schema replaced by it,
/// whole: nothing inside the replaced position, nor inside what replaces it, is walked. Every
/// other position is rebuilt of what it holds, those inside it walked as [`positions`] walks
/// them, and each value that is not a position kept as written.
pub(crate) fn replaced(
    schema: &Map<String, Value>,
    replace: &mut impl FnMut(&Map<String, Value>) -> Option<Map<String, Value>>,
) -> Map<String, Value> {
    if let Some(schema) = replace(schema) {
        return schema;
    }
    let mut inside = |value: &Value| match value {
        Value::Object(schema) => Value::Object(replaced(schema, replace)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
            value.clone()
        }
    };
    schema
        .iter()
        .map(|(keyword, value)| {
            let value = match value {
                Value::Object(_) if ONE.contains(&keyword.as_str()) => inside(value),
                Value::Object(object) if BY_KEY.contains(&keyword.as_str()) => Value::Object(
                    object
                        .iter()
                        .map(|(key, value)| (key.clone(), inside(value)))
                        .collect(),
                ),
                Value::Array(items) if LISTED.contains(&keyword.as_str()) => {
                    Value::Array(items.iter().map(&mut inside).collect())
                }
                Value::Null
                | Value::Bool(_)
                | Value::Number(_)
                | Value::String(_)
                | Value::Array(_)
                | Value::Object(_) => value.clone(),
            };
            (keyword.clone(), value)
        })
        .collect()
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

/// Returns what `position` says, with its own `x-takes`, that a node may write there; none where
/// it says nothing, or what it says is not one of the three (manifest §2).
pub(crate) fn takes(position: &Map<String, Value>) -> Option<Takes> {
    let said = position.get("x-takes")?;
    TAKES
        .into_iter()
        .find(|(name, _)| said.as_str() == Some(name))
        .map(|(_, takes)| takes)
}

/// Returns whether `position` is an object's, as its own `type` says: it names `object`, and no
/// other type.
pub(super) fn object(position: &Map<String, Value>) -> bool {
    types(position)
        .is_some_and(|types| !types.is_empty() && types.iter().all(|name| *name == "object"))
}

/// Returns whether `position`, at `at`, holds a keyword of the language of types that this
/// build does not read, with a finding at each such keyword that it does not check it.
pub(super) fn unread(findings: &mut Findings, at: &Pointer, position: &Map<String, Value>) -> bool {
    let mut unread = false;
    for keyword in UNREAD
        .into_iter()
        .filter(|keyword| position.contains_key(*keyword))
    {
        let quoted = Value::from(keyword);
        let message =
            format!("This build does not check {quoted} where the type of a position is read.");
        findings.add(at.key(keyword), message);
        unread = true;
    }
    unread
}
