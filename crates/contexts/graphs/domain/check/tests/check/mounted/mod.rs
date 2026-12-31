// SPDX-License-Identifier: Apache-2.0
//! A node of a mounted process, checked by its kind's manifest in the lock file beside the document:
//! its ports and the edges that leave them, its fields and its configuration, and what a graph gives
//! of its work. What the tests share: a document with such a node, changed in one place, and what
//! the check makes of it beside the manifest of `shop.pack@1`.

mod node;
mod work;

use kinegraph_check::Graph;
use serde_json::{Value, json};

use crate::document::{Found, changed, checked_beside};
use crate::lock::{pack, projects};

/// Returns a document of a start, `pack`, a node of `shop.pack@1`, and a transform after each port
/// of `pack` on which a firing ends: `sent` after `packed`, `kept` after `abandoned` and `late`
/// after `failed`, the first and the last of which read what `pack` emitted. `pack` states no
/// `on_error` and no `timeout_seconds`.
fn packing() -> Value {
    json!({
        "kinegraph": 1,
        "name": "packing",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "pack", "kind": "shop.pack@1", "with": {"order_id": {"$expr": "input.order_id"}}},
            {"id": "sent", "kind": "transform@1", "with": {"value": {"$expr": "steps.pack.output"}}},
            {"id": "kept", "kind": "transform@1", "with": {"value": true}},
            {"id": "late", "kind": "transform@1", "with": {"value": {"$expr": "steps.pack.output"}}}
        ],
        "edges": [
            {"from": "start", "to": "pack"},
            {"from": "pack", "port": "packed", "to": "sent"},
            {"from": "pack", "port": "abandoned", "to": "kept"},
            {"from": "pack", "port": "failed", "to": "late"}
        ]
    })
}

/// Returns what the check makes of [`packing`] with `value` at `at`, or with nothing there where
/// `value` is none, beside the lock file that holds `shop.pack@1` alone.
fn checked_with(at: &str, value: Option<Value>) -> Result<Graph, Vec<Found>> {
    checked_beside(
        &changed(packing(), at, value),
        &projects::lock_file(&[pack()]),
    )
}

/// Returns the findings that refuse [`packing`] with `value` at `at`; none where it is checked.
fn found_with(at: &str, value: Value) -> Vec<Found> {
    checked_with(at, Some(value)).err().unwrap_or_default()
}
