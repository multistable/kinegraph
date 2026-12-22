// SPDX-License-Identifier: Apache-2.0
//! An effect's configuration as its firing starts (machine §5.2, types §2.5): each field that its node writes, by the form that the graph gives it, worked out over what the node reads.

use check::{Effect, Formed};
use pointer::Pointer;
use serde_json::{Map, Value};

use crate::values::{Failed, resolve};

/// Returns the position of the field `field` of the configuration of the node at `place` in the document's `nodes`: `/nodes/<place>/with/<field>`, with the field's name written as RFC 6901 writes a token.
///
/// An expression that the graph gives carries no place, and the fields of a configuration stand by name and not in the order written, so the position is built from the node's place in [`Graph::nodes`](check::Graph::nodes), which is the document's order, and the field's name. A position inside a field is built from the field's by the readers of a value as written, as a transform's is.
pub(crate) fn configuration_position(place: usize, field: &str) -> Pointer {
    Pointer::root()
        .key("nodes")
        .index(place)
        .key("with")
        .key(field)
}

/// Returns what `formed`, which stands at `at`, gives over `data`, what its reader reads: a literal gives itself; an expression what it gives, or none where it gives none; and an object or a list what [`resolve`] gives of it as written (document §4, types §2.6). It is total over the forms that the graph gives a value.
///
/// # Errors
///
/// Returns where the expression stands where it fails as it runs; or, of an object or a list, where an expression in it does, or its text is no expression that this build reads, which the check refuses before a graph is made.
pub(crate) fn resolve_formed(
    formed: &Formed,
    at: &Pointer,
    data: &Value,
) -> Result<Option<Value>, Failed> {
    match formed {
        Formed::Literal(value) => Ok(Some(value.clone())),
        Formed::Expression(expression) => {
            (expression.parsed().evaluate(data)).map_err(|_| Failed {
                position: at.clone(),
            })
        }
        // The check gives a field an object or a list where a literal part stands beside an expression in it. Such a value is read as a transform's value is, through the value as written: each expression in it gives its value at its own position, and a member or an item that gives none is left out.
        Formed::Object(_) | Formed::List(_) => resolve(&formed.written(), at, data),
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
