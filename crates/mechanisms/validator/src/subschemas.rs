// SPDX-License-Identifier: Apache-2.0
//! The subschemas of a schema, as the package finds them for its draft, and the first of them
//! that states `$schema` or `$id`, which only the root may state.
//!
//! The package knows which keywords hold a schema, so a key of `properties` that is named
//! `$id`, or an object inside `const`, is no subschema and states nothing here.

use std::collections::BTreeSet;

use jsonschema::Draft;
use pointer::Pointer;
use serde_json::Value;

use crate::Unread;

/// Returns the address of `value`, which tells one value of a schema from every other.
fn address(value: &Value) -> usize {
    std::ptr::from_ref(value).addr()
}

/// Adds the address of each subschema below `schema`, at every depth, to `found`.
fn gather(draft: Draft, schema: &Value, found: &mut BTreeSet<usize>) {
    for subschema in draft.subresources_of(schema) {
        if found.insert(address(subschema)) {
            gather(draft, subschema, found);
        }
    }
}

/// Returns why the first object at or below `value`, which stands at `at`, in the order in which
/// the schema is written, is not read: a subschema that states `$schema`, which would bring in
/// a draft of its own, or `$id`, which would start a schema of its own.
fn first(
    draft: Draft,
    value: &Value,
    at: &Pointer,
    subschemas: &BTreeSet<usize>,
) -> Option<Unread> {
    if subschemas.contains(&address(value)) {
        if value.get("$schema").is_some() {
            return Some(Unread::Draft {
                at: at.key("$schema"),
            });
        }
        if draft.create_resource_ref(value).id().is_some() {
            return Some(Unread::Embedded { at: at.key("$id") });
        }
    }
    match value {
        Value::Object(keys) => {
            (keys.iter()).find_map(|(key, inner)| first(draft, inner, &at.key(key), subschemas))
        }
        Value::Array(items) => (items.iter().enumerate())
            .find_map(|(index, inner)| first(draft, inner, &at.index(index), subschemas)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => None,
    }
}

/// Returns why `schema` is not read where a subschema below its root states `$schema` or `$id`:
/// the first such, in the order in which the schema is written.
pub(crate) fn stated_below_the_root(draft: Draft, schema: &Value) -> Option<Unread> {
    let mut subschemas = BTreeSet::new();
    gather(draft, schema, &mut subschemas);
    first(draft, schema, &Pointer::root(), &subschemas)
}

/// Returns whether `position` is `schema` itself or a subschema of it, at any depth, as the
/// package finds them for its draft: a value of `properties`, say, is no subschema, though each
/// of its members is.
pub(crate) fn is_subschema(draft: Draft, schema: &Value, position: &Value) -> bool {
    let mut subschemas = BTreeSet::new();
    gather(draft, schema, &mut subschemas);
    address(position) == address(schema) || subschemas.contains(&address(position))
}
