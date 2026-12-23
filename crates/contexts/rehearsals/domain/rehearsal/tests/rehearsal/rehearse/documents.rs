// SPDX-License-Identifier: Apache-2.0
//! The documents that the rehearsal's tests rehearse: the thin workflow, alone or with a node of another kind that it never reaches, a document of two waits or one of three, and one of a transform that reads the run's space.

use serde_json::{Value, json};

/// A document that the rehearsal's tests rehearse.
#[derive(Clone, Copy)]
pub(super) enum Document {
    /// The thin workflow ([`thin`]).
    Thin,
    /// The thin workflow, with a node of `shop.cancel` that it never reaches ([`thin_and_cancel`]).
    ThinAndCancel,
    /// A start and two waits after it, `b` and then `a` ([`waits`]).
    Waits(u32, u32, Guarded),
    /// A start, two waits one after the other, and a third wait after the start ([`chained`]).
    Chained,
    /// A start and a transform that reads the run's space ([`here`]).
    Here,
}

impl Document {
    /// Returns the document's text.
    #[cfg(test)]
    pub(super) fn text(self) -> String {
        match self {
            Self::Thin => thin(),
            Self::ThinAndCancel => thin_and_cancel(),
            Self::Waits(b_seconds, a_seconds, guarded) => waits(b_seconds, a_seconds, guarded),
            Self::Chained => chained(),
            Self::Here => here(),
        }
    }
}

/// Returns the text of the document `thin`, the thin workflow: a start; a transform `shape` that reads the input's `cents`; a switch `route` that makes `big` active where they are more than 100, and else its default `small`; the effect `refund` of `shop.refund@1` on `big`; and the wait `pause` of 30 days on `small`. The run's output is `{"done": true}`, and its input holds `cents`.
#[cfg(test)]
fn thin() -> String {
    json!({
        "kinegraph": 1,
        "name": "thin",
        "input_schema": {"type": "object", "required": ["cents"]},
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "shape", "kind": "transform@1", "with": {"value": {"cents": {"$expr": "input.cents"}}}},
            {"id": "route", "kind": "switch@1", "with": {
                "cases": [{"port": "big", "when": {"$expr": "steps.shape.output.value.cents > 100"}}],
                "default_port": "small"
            }},
            {"id": "refund", "kind": "shop.refund@1", "with": {"order_id": "o1"}},
            {"id": "pause", "kind": "wait@1", "with": {"duration_seconds": 2_592_000}}
        ],
        "edges": [
            {"from": "start", "to": "shape"},
            {"from": "shape", "to": "route"},
            {"from": "route", "port": "big", "to": "refund"},
            {"from": "route", "port": "small", "to": "pause"}
        ],
        "output": {"done": true}
    })
    .to_string()
}

/// Returns the text of the thin workflow ([`thin`]) with one more case of its switch, `never`, which is never made active, and the effect `cancel` of `shop.cancel@1` on it. So the revision holds the manifest of `shop.cancel` before that of `shop.refund`, by their kinds' order.
#[cfg(test)]
fn thin_and_cancel() -> String {
    let mut document: Value = serde_json::from_str(&thin()).unwrap();
    if let Some(nodes) = document["nodes"].as_array_mut() {
        nodes.push(json!({"id": "cancel", "kind": "shop.cancel@1", "with": {"order_id": "o1"}}));
    }
    if let Some(cases) = document["nodes"][2]["with"]["cases"].as_array_mut() {
        cases.push(json!({"port": "never", "when": {"$expr": "false"}}));
    }
    if let Some(edges) = document["edges"].as_array_mut() {
        edges.push(json!({"from": "route", "port": "never", "to": "cancel"}));
    }
    document.to_string()
}

/// Returns the text of a document of a start and the transform `here` after it, whose `value` is the run's space, with the output `{"done": true}` and no `input_schema`.
#[cfg(test)]
fn here() -> String {
    json!({
        "kinegraph": 1,
        "name": "here",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "here", "kind": "transform@1", "with": {"value": {"$expr": "space"}}}
        ],
        "edges": [{"from": "start", "to": "here"}],
        "output": {"done": true}
    })
    .to_string()
}

/// Returns the text of a document of a start and two waits after it, `b` of `b_seconds` and then `a` of `a_seconds`, in that order in its nodes and in its edges, so that the document's order is not the order of their ids; the edge from the start to `a` holds a guard where `guarded` says so, and the output is `{"done": true}`.
#[cfg(test)]
fn waits(b_seconds: u32, a_seconds: u32, guarded: Guarded) -> String {
    let mut to_a = json!({"from": "start", "to": "a"});
    if let (Guarded::Yes, Some(edge)) = (guarded, to_a.as_object_mut()) {
        edge.insert("when".to_owned(), json!({"$expr": "true"}));
    }
    let edges = vec![json!({"from": "start", "to": "b"}), to_a];
    json!({
        "kinegraph": 1,
        "name": "waits",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "b", "kind": "wait@1", "with": {"duration_seconds": b_seconds}},
            {"id": "a", "kind": "wait@1", "with": {"duration_seconds": a_seconds}}
        ],
        "edges": edges,
        "output": {"done": true}
    })
    .to_string()
}

/// Returns the text of a document of a start, the wait `x` of 30 seconds after it and the wait `y` of 30 seconds after `x`, and the wait `z` of 60 seconds after the start, with the output `{"done": true}`. So `z`, owed at the start, and `y`, owed 30 seconds later, are due at one instant, and `y`'s id is the lesser.
#[cfg(test)]
fn chained() -> String {
    json!({
        "kinegraph": 1,
        "name": "chained",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "x", "kind": "wait@1", "with": {"duration_seconds": 30}},
            {"id": "y", "kind": "wait@1", "with": {"duration_seconds": 30}},
            {"id": "z", "kind": "wait@1", "with": {"duration_seconds": 60}}
        ],
        "edges": [
            {"from": "start", "to": "x"},
            {"from": "x", "to": "y"},
            {"from": "start", "to": "z"}
        ],
        "output": {"done": true}
    })
    .to_string()
}

/// Whether the edge from the start to `a` of [`waits`] holds a guard.
#[derive(Clone, Copy)]
pub(super) enum Guarded {
    /// It holds the guard `true`.
    Yes,
    /// It holds none.
    No,
}
