// SPDX-License-Identifier: Apache-2.0
//! An effect's configuration as its firing starts (machine §5.2, types §2.5): each field that its node writes, by the form that the graph gives it, worked out over what the node reads.

use check::{Effect, Formed};
use pointer::Pointer;
use serde_json::{Map, Value};

use crate::values::{Failed, evaluate};

/// Returns the position of the field `field` of the configuration of the node at `place` in the document's `nodes`: `/nodes/<place>/with/<field>`, with the field's name written as RFC 6901 writes a token.
///
/// An expression that the graph gives carries no place, and the fields of a configuration stand by name and not in the order written, so the position is built from the node's place in [`Graph::nodes`](check::Graph::nodes), which is the document's order, and the field's name. A position inside a field is built from the field's, by each member's key and each item's index, as [`resolve_formed`] and [`formed_expressions`] walk a value by its form.
pub(crate) fn configuration_position(place: usize, field: &str) -> Pointer {
    Pointer::root()
        .key("nodes")
        .index(place)
        .key("with")
        .key(field)
}

/// Returns what `formed`, which stands at `at`, gives over `data`, what its reader reads: a literal gives itself; an expression what it gives, or none where it gives none; and an object or a list the same members, by key, or items, each worked out, where a member or an item that gives no value is left out (document §4, types §2.6). It is total over the forms that the graph gives a value.
///
/// # Errors
///
/// Returns where the expression stands where it fails as it runs, or where its text is no expression that this build reads, which the start refuses.
pub(crate) fn resolve_formed(
    formed: &Formed,
    at: &Pointer,
    data: &Value,
) -> Result<Option<Value>, Failed> {
    match formed {
        Formed::Literal(value) => Ok(Some(value.clone())),
        Formed::Expression(expression) => evaluate(expression.text(), at, data),
        Formed::Object(members) => {
            let mut worked_out = Map::new();
            for (key, member) in members {
                if let Some(member) = resolve_formed(member, &at.key(key), data)? {
                    worked_out.insert(key.clone(), member);
                }
            }
            Ok(Some(Value::Object(worked_out)))
        }
        Formed::List(items) => {
            let mut worked_out = Vec::new();
            for (index, item) in items.iter().enumerate() {
                if let Some(item) = resolve_formed(item, &at.index(index), data)? {
                    worked_out.push(item);
                }
            }
            Ok(Some(Value::Array(worked_out)))
        }
    }
}

/// Puts each expression of `formed`, which stands at `at`, in `found`, with where it stands and its text: an object's members by key, and a list's items in order.
pub(crate) fn formed_expressions<'f>(
    formed: &'f Formed,
    at: &Pointer,
    found: &mut Vec<(Pointer, &'f str)>,
) {
    match formed {
        Formed::Literal(_) => {}
        Formed::Expression(expression) => found.push((at.clone(), expression.text())),
        Formed::Object(members) => {
            for (key, member) in members {
                formed_expressions(member, &at.key(key), found);
            }
        }
        Formed::List(items) => {
            for (index, item) in items.iter().enumerate() {
                formed_expressions(item, &at.index(index), found);
            }
        }
    }
}

/// Returns the configuration of the effect of the node at `place`, each field worked out over `data`, what the node reads; a field that gives no value is left out, as a member of a value is (types §2.6). Nothing here holds it to its kind's `config`: the caller validates what this gives.
///
/// # Errors
///
/// Returns where the first expression that fails stands, of the fields taken by name.
pub(crate) fn resolve_configuration(
    effect: &Effect,
    place: usize,
    data: &Value,
) -> Result<Map<String, Value>, Failed> {
    let mut resolved = Map::new();
    for (field, formed) in effect.configuration() {
        let at = configuration_position(place, field);
        if let Some(value) = resolve_formed(formed, &at, data)? {
            resolved.insert(field.clone(), value);
        }
    }
    Ok(resolved)
}
