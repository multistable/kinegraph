// SPDX-License-Identifier: Apache-2.0
//! The configuration of a node whose work is done outside the machine, an effect's or a mounted process's, as its firing starts (machine §5.2, types §2.5): each field that its node writes, by the form that the graph gives it, worked out over what the node reads.

use check::{Manifested, positions};
use serde_json::{Map, Value};

use crate::values::{Failed, resolve};

/// Returns the configuration of `manifested`, that of the node at `place`, each field worked out over `data`, what the node reads; a field that gives no value is left out, as a member of a value is (types §2.6). Nothing here validates it against its kind's `config`: the caller does.
///
/// # Errors
///
/// Returns where the first expression that fails stands, of the fields taken by name.
pub(crate) fn resolve_configuration(
    manifested: &Manifested,
    place: usize,
    data: &Value,
) -> Result<Map<String, Value>, Failed> {
    let mut resolved = Map::new();
    for (field, formed) in manifested.configuration() {
        let at = positions::field(place, field);
        if let Some(value) = resolve(formed, &at, data)? {
            resolved.insert(field.clone(), value);
        }
    }
    Ok(resolved)
}
