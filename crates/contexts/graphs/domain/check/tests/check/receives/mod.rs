// SPDX-License-Identifier: Apache-2.0
//! A receive, and the region that its port opens: what the check takes and refuses of the node and
//! what a graph gives of it, the joins and the nodes that a region takes, what is judged of a region
//! beside a fault of another kind, and what the output reads of one. What the tests share: a document with a receive, changed in one place.

mod faults;
mod node;
mod reads;
mod regions;

use serde_json::{Value, json};

use crate::document::{Found, changed, checked};
use crate::reads::{edge, expr, transform};

/// Returns a document of a start with a transform `sent` after it, and `asked`, a receive named
/// `nudge` whose messages hold `by`, a text, with a transform `told` after it, which reads `by`.
fn nudged() -> Value {
    json!({
        "kinegraph": 1,
        "name": "nudged",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            transform("sent", &json!(true)),
            {"id": "asked", "kind": "receive@1", "with": {
                "name": "nudge",
                "data_schema": {"type": "object", "properties": {"by": {"type": "string"}}, "required": ["by"]},
                "cap": 3
            }},
            transform("told", &expr("steps.asked.output.by"))
        ],
        "edges": [edge("start", "sent"), edge("asked", "told")]
    })
}

/// Returns the findings that refuse [`nudged`] with `value` at `at`, or with nothing there where
/// `value` is none; none where it is checked.
fn found_with(at: &str, value: Option<Value>) -> Vec<Found> {
    found_of(&changed(nudged(), at, value))
}

/// Returns the findings that refuse `document`; none where it is checked.
fn found_of(document: &Value) -> Vec<Found> {
    checked(document).err().unwrap_or_default()
}
