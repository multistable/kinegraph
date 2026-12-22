// SPDX-License-Identifier: Apache-2.0
//! A value as a document writes it (document §4): a literal, with an expression at any position inside an object or a list that it writes; and what the value gives once each of its expressions is evaluated over what its reader reads (types §2.6).

pub(crate) mod configuration;
pub(crate) mod guard;
pub(crate) mod reading;

use jsonata::Expression;
use pointer::Pointer;
use serde_json::{Map, Value};

/// What stands at a position that holds an object with the key `$expr` (document §4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Written<'v> {
    /// An expression: an object with the one key `$expr`, whose value is this text.
    Expression(&'v str),
    /// An object with the key `$expr` that is no expression, and so no literal either: one with another key, or whose `$expr` is not text.
    NoExpression,
}

/// Why a value or a guard could not be worked out: the expression or the guard at `position` failed as it ran, or a guard gave no boolean (types §2.4); or its text is no expression that this build reads, which the check refuses before a graph is made.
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

/// Returns what stands at `value`, where it is an object with the key `$expr`; or none where it is a literal.
fn written(value: &Value) -> Option<Written<'_>> {
    let Value::Object(object) = value else {
        return None;
    };
    let text = object.get("$expr")?;
    Some(match text {
        Value::String(text) if object.len() == 1 => Written::Expression(text),
        Value::Null
        | Value::Bool(_)
        | Value::Number(_)
        | Value::String(_)
        | Value::Array(_)
        | Value::Object(_) => Written::NoExpression,
    })
}

/// Returns each position of `value`, which stands at `at`, that holds an object with the key `$expr`, with what stands there, in the order in which the document writes them: an object's members in their order, and a list's items. A position inside an expression's object is the expression's, and is not walked.
pub(crate) fn expressions<'v>(value: &'v Value, at: &Pointer) -> Vec<(Pointer, Written<'v>)> {
    let mut found = Vec::new();
    gather(value, at, &mut found);
    found
}

/// Puts each position of `value`, at `at`, that holds an object with the key `$expr` in `found`, in order.
fn gather<'v>(value: &'v Value, at: &Pointer, found: &mut Vec<(Pointer, Written<'v>)>) {
    if let Some(written) = written(value) {
        found.push((at.clone(), written));
        return;
    }
    match value {
        Value::Object(object) => {
            for (key, member) in object {
                gather(member, &at.key(key), found);
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                gather(item, &at.index(index), found);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// Returns what `value`, which stands at `at`, gives over `data`, what its reader reads: a literal gives itself; an expression the value that it gives, or none where it gives none; and an object or a list the same members or items, each worked out, where a member or an item that gives no value is left out (types §2.6). So a value gives none only where it is an expression that gives none.
///
/// # Errors
///
/// Returns where the first expression in the document's order that fails as it runs stands, or one whose text this build does not read, which the check refuses before a graph is made (document §4, types §2.4).
pub(crate) fn resolve(value: &Value, at: &Pointer, data: &Value) -> Result<Option<Value>, Failed> {
    let failed = || Failed {
        position: at.clone(),
    };
    if let Some(written) = written(value) {
        return match written {
            Written::Expression(text) => evaluate(text, at, data),
            Written::NoExpression => Err(failed()),
        };
    }
    Ok(Some(match value {
        Value::Object(object) => {
            let mut worked_out = Map::new();
            for (key, member) in object {
                if let Some(member) = resolve(member, &at.key(key), data)? {
                    worked_out.insert(key.clone(), member);
                }
            }
            Value::Object(worked_out)
        }
        Value::Array(items) => {
            let mut worked_out = Vec::new();
            for (index, item) in items.iter().enumerate() {
                if let Some(item) = resolve(item, &at.index(index), data)? {
                    worked_out.push(item);
                }
            }
            Value::Array(worked_out)
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => value.clone(),
    }))
}

/// Returns what the expression whose text is `text`, which stands at `at`, gives over `data`, what its reader reads, or none where it gives none (types §2.4).
///
/// # Errors
///
/// Returns `at` where the expression fails as it runs, or where its text is no expression that this build reads, which the check refuses before a graph is made.
fn evaluate(text: &str, at: &Pointer, data: &Value) -> Result<Option<Value>, Failed> {
    parse(text)
        .and_then(|expression| expression.evaluate(data).ok())
        .ok_or_else(|| Failed {
            position: at.clone(),
        })
}

/// Returns the expression whose text is `text`, as `JSONata` parses it within the bounds of an expression (bounds §2), or none where it reads none. Only a value read as the document writes it is parsed here: the graph gives every other expression parsed, and the check refuses one that it cannot parse before a graph is made.
pub(crate) fn parse(text: &str) -> Option<Expression> {
    Expression::parse(
        text,
        jsonata::Bounds {
            characters: graphs::bounds::MOST_EXPRESSION_CHARACTERS,
            depth: graphs::bounds::MOST_EXPRESSION_DEPTH,
        },
    )
    .ok()
}
