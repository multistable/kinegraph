// SPDX-License-Identifier: Apache-2.0
//! A value by the form that the check gave it (document §4): a literal; an expression, parsed; or an object or a list with an expression at a position inside it, member by member or item by item; and what the value gives once each of its expressions is evaluated over what its reader reads (types §2.6). The machine neither looks for `$expr` nor parses a text: the graph gives each expression parsed, within its bounds.

pub(crate) mod configuration;
pub(crate) mod guard;
pub(crate) mod reading;
pub(crate) mod violation;

use check::Formed;
use pointer::Pointer;
use serde_json::{Map, Value};

/// Why a value or a guard could not be worked out: the expression or the guard at `position` failed as it ran, or a guard gave no boolean (types §2.4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Failed {
    /// Where the expression stands: a JSON Pointer into the document.
    pub(crate) position: Pointer,
}

/// Returns the position of a transform's `value`, of the node at `place` in the document's `nodes`.
pub(crate) fn transform_value(place: usize) -> Pointer {
    Pointer::root()
        .key("nodes")
        .index(place)
        .key("with")
        .key("value")
}

/// Returns the position of the document's `output`.
pub(crate) fn output() -> Pointer {
    Pointer::root().key("output")
}

/// Returns what `formed`, which stands at `at`, gives over `data`, what its reader reads: a literal gives itself; an expression the value that it gives, or none where it gives none; and an object or a list the same members or items, each worked out at its own position, where a member or an item that gives no value is left out (types §2.6). So a value gives none only where it is an expression that gives none.
///
/// # Errors
///
/// Returns where the first expression that fails as it runs stands, an object's members taken by their keys, as the graph holds them, and a list's items in their order (types §2.4).
pub(crate) fn resolve(
    formed: &Formed,
    at: &Pointer,
    data: &Value,
) -> Result<Option<Value>, Failed> {
    Ok(Some(match formed {
        Formed::Literal(value) => value.clone(),
        Formed::Expression(expression) => {
            return expression.parsed().evaluate(data).map_err(|_| Failed {
                position: at.clone(),
            });
        }
        Formed::Object(members) => {
            let mut worked_out = Map::new();
            for (key, member) in members {
                if let Some(member) = resolve(member, &at.key(key), data)? {
                    worked_out.insert(key.clone(), member);
                }
            }
            Value::Object(worked_out)
        }
        Formed::List(items) => {
            let mut worked_out = Vec::new();
            for (index, item) in items.iter().enumerate() {
                if let Some(item) = resolve(item, &at.index(index), data)? {
                    worked_out.push(item);
                }
            }
            Value::Array(worked_out)
        }
    }))
}
