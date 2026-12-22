// SPDX-License-Identifier: Apache-2.0
//! An effect's configuration as its firing starts (machine §5.2, types §2.5): each field that its node writes, by the form that the graph gives it, worked out over what the node reads.

use check::Effect;
use pointer::Pointer;
use serde_json::{Map, Value};

use crate::values::{Failed, resolve};

/// Returns the position of the field `field` of the configuration of the node at `place` in the document's `nodes`: `/nodes/<place>/with/<field>`, with the field's name written as RFC 6901 writes a token.
///
/// An expression that the graph gives carries no place, and the fields of a configuration stand by name and not in the order written, so the position is built from the node's place in [`Graph::nodes`](check::Graph::nodes), which is the document's order, and the field's name. A position inside a field is built from the field's by the readers of a value by its form, as a transform's is.
pub(crate) fn configuration_position(place: usize, field: &str) -> Pointer {
    Pointer::root()
        .key("nodes")
        .index(place)
        .key("with")
        .key(field)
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
        if let Some(value) = resolve(formed, &at, data)? {
            resolved.insert(field.clone(), value);
        }
    }
    Ok(resolved)
}
