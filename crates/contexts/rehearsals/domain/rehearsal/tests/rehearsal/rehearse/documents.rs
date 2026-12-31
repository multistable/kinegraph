// SPDX-License-Identifier: Apache-2.0
//! The documents that the rehearsal's tests rehearse: the runners' suite's thin workflow, alone or with a node of another kind that it never reaches, a document of two waits or one of three, and one of a transform that reads the run's space.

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

/// Returns the text of the document `thin`, the thin workflow of the runners' suite, as its cases describe it ([`runner::cases`]).
#[cfg(test)]
fn thin() -> String {
    crate::case("thin_big").document.to_owned()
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

/// Returns the text of a document of a start and two waits after it, `b` of `b_seconds` and then `a` of `a_seconds`, in that order in its nodes and in its edges, so that the document's order is not the order of their ids; where `guarded` says so, the edge from the start to `a` holds a guard, `pack`, of the mounted process `shop.pack@1`, is after the start, and the receive `asked` stands after `pack` in the nodes; and the output is `{"done": true}`.
#[cfg(test)]
fn waits(b_seconds: u32, a_seconds: u32, guarded: Guarded) -> String {
    let mut nodes = vec![
        json!({"id": "start", "kind": "on_start@1"}),
        json!({"id": "b", "kind": "wait@1", "with": {"duration_seconds": b_seconds}}),
        json!({"id": "a", "kind": "wait@1", "with": {"duration_seconds": a_seconds}}),
    ];
    let mut to_a = json!({"from": "start", "to": "a"});
    let mut edges = vec![json!({"from": "start", "to": "b"})];
    if let (Guarded::BesidePackAndReceive, Some(edge)) = (guarded, to_a.as_object_mut()) {
        edge.insert("when".to_owned(), json!({"$expr": "true"}));
        nodes.push(json!({"id": "pack", "kind": "shop.pack@1"}));
        nodes.push(json!({"id": "asked", "kind": "receive@1", "with": {"name": "nudge"}}));
        edges.push(json!({"from": "start", "to": "pack"}));
    }
    edges.push(to_a);
    json!({
        "kinegraph": 1,
        "name": "waits",
        "nodes": nodes,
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

/// Whether the document of [`waits`] holds what this build's rehearsal does not carry out.
#[derive(Clone, Copy)]
pub(super) enum Guarded {
    /// The edge from the start to `a` holds the guard `true`, `pack`, of the mounted process `shop.pack@1`, is after the start too, and the document holds the receive `asked`.
    BesidePackAndReceive,
    /// It holds nothing of the kind.
    No,
}
