// SPDX-License-Identifier: Apache-2.0
//! The documents that the rehearsal's tests rehearse: the runners' suite's thin workflow, alone or with a node of another kind that it never reaches, a document of two waits or one of three, one of a transform that reads the run's space, three of the mounted process `shop.pack`, and one of a receive.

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
    /// A start, a mounted process, and a transform of what it gives ([`packing`]).
    Packing(Failing),
    /// A start, a wait, two mounted processes after it, and a longer wait beside them ([`packing_late`]).
    PackingLate,
    /// A start, and after it a wait, a mounted process and another wait ([`packing_between`]).
    PackingBetween,
    /// A start and a wait, and a receive that takes as many messages as the number, with a transform after it ([`nudged`]).
    Nudged(u32, Packed),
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
            Self::Packing(failing) => packing(failing),
            Self::PackingLate => packing_late(),
            Self::PackingBetween => packing_between(),
            Self::Nudged(cap, packed) => nudged(cap, packed),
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

/// Returns the text of a document of a start and two waits after it, `b` of `b_seconds` and then `a` of `a_seconds`, in that order in its nodes and in its edges, so that the document's order is not the order of their ids; where `guarded` says so, the edge from the start to `a` holds a guard, and the receive `asked` stands after the waits in the nodes; and the output is `{"done": true}`.
#[cfg(test)]
fn waits(b_seconds: u32, a_seconds: u32, guarded: Guarded) -> String {
    let mut nodes = vec![
        json!({"id": "start", "kind": "on_start@1"}),
        json!({"id": "b", "kind": "wait@1", "with": {"duration_seconds": b_seconds}}),
        json!({"id": "a", "kind": "wait@1", "with": {"duration_seconds": a_seconds}}),
    ];
    let mut to_a = json!({"from": "start", "to": "a"});
    if let (Guarded::BesideReceive, Some(edge)) = (guarded, to_a.as_object_mut()) {
        edge.insert("when".to_owned(), json!({"$expr": "true"}));
        nodes.push(json!({"id": "asked", "kind": "receive@1", "with": {"name": "nudge"}}));
    }
    let edges = vec![json!({"from": "start", "to": "b"}), to_a];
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

/// Returns the text of a document of a start, `pack`, of the mounted process `shop.pack@1`, after it, and the transform `sent` on its port `packed`, whose `value` is what `pack` emitted; and where `failing` says so, the transform `told`, of the same `value`, on its port `failed`; with the output `{"done": true}`.
#[cfg(test)]
fn packing(failing: Failing) -> String {
    let read = |id| json!({"id": id, "kind": "transform@1", "with": {"value": {"$expr": "steps.pack.output"}}});
    let mut nodes = vec![
        json!({"id": "start", "kind": "on_start@1"}),
        json!({"id": "pack", "kind": "shop.pack@1"}),
        read("sent"),
    ];
    let mut edges = vec![
        json!({"from": "start", "to": "pack"}),
        json!({"from": "pack", "port": "packed", "to": "sent"}),
    ];
    match failing {
        Failing::Answered => {
            nodes.push(read("told"));
            edges.push(json!({"from": "pack", "port": "failed", "to": "told"}));
        }
        Failing::Unanswered => {}
    }
    json!({
        "kinegraph": 1,
        "name": "packing",
        "nodes": nodes,
        "edges": edges,
        "output": {"done": true}
    })
    .to_string()
}

/// Returns the text of a document of a start, the wait `x` of 60 seconds after it, `pack` and `label`, two nodes of the mounted process `shop.pack@1`, after `x`, and the wait `rest` of an hour after the start, with the output `{"done": true}`.
#[cfg(test)]
fn packing_late() -> String {
    json!({
        "kinegraph": 1,
        "name": "packing-late",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "x", "kind": "wait@1", "with": {"duration_seconds": 60}},
            {"id": "pack", "kind": "shop.pack@1"},
            {"id": "label", "kind": "shop.pack@1"},
            {"id": "rest", "kind": "wait@1", "with": {"duration_seconds": 3600}}
        ],
        "edges": [
            {"from": "start", "to": "x"},
            {"from": "x", "to": "pack"},
            {"from": "x", "to": "label"},
            {"from": "start", "to": "rest"}
        ],
        "output": {"done": true}
    })
    .to_string()
}

/// Returns the text of a document of a start and, after it, the wait `b` of 60 seconds, `pack`, of the mounted process `shop.pack@1`, and the wait `a` of 60 seconds, in that order in its nodes and in its edges, so that the document's order is not that of their ids; with the output `{"done": true}`.
#[cfg(test)]
fn packing_between() -> String {
    let wait = |id| json!({"id": id, "kind": "wait@1", "with": {"duration_seconds": 60}});
    json!({
        "kinegraph": 1,
        "name": "packing-between",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            wait("b"),
            {"id": "pack", "kind": "shop.pack@1"},
            wait("a")
        ],
        "edges": [
            {"from": "start", "to": "b"},
            {"from": "start", "to": "pack"},
            {"from": "start", "to": "a"}
        ],
        "output": {"done": true}
    })
    .to_string()
}

/// Returns the text of a document of a start and the wait `pause` of 60 seconds after it; the receive `asked`, named `nudge`, of `cap` messages that each hold a text `by`, and the transform `told` after it, whose `value` is that text; and, where `packed` says so, `pack`, of the mounted process `shop.pack@1`, after the start, after `pause` or after `asked`; with the output `{"done": true}`.
#[cfg(test)]
fn nudged(cap: u32, packed: Packed) -> String {
    let mut nodes = vec![
        json!({"id": "start", "kind": "on_start@1"}),
        json!({"id": "pause", "kind": "wait@1", "with": {"duration_seconds": 60}}),
        json!({"id": "asked", "kind": "receive@1", "with": {
            "name": "nudge",
            "cap": cap,
            "data_schema": {"type": "object", "properties": {"by": {"type": "string"}}, "required": ["by"]}
        }}),
        json!({"id": "told", "kind": "transform@1", "with": {"value": {"$expr": "steps.asked.output.by"}}}),
    ];
    let mut edges = vec![
        json!({"from": "start", "to": "pause"}),
        json!({"from": "asked", "to": "told"}),
    ];
    let before = match packed {
        Packed::No => None,
        Packed::BesideTheWait => Some("start"),
        Packed::AfterTheWait => Some("pause"),
        Packed::AfterTheReceive => Some("asked"),
    };
    if let Some(before) = before {
        nodes.push(json!({"id": "pack", "kind": "shop.pack@1"}));
        edges.push(json!({"from": before, "to": "pack"}));
    }
    json!({
        "kinegraph": 1,
        "name": "nudged",
        "nodes": nodes,
        "edges": edges,
        "output": {"done": true}
    })
    .to_string()
}

/// Whether the document of [`nudged`] holds the mounted process `pack`, and after what.
#[derive(Clone, Copy)]
pub(super) enum Packed {
    /// It holds none.
    No,
    /// After the start, beside the wait.
    BesideTheWait,
    /// After the wait.
    AfterTheWait,
    /// After the receive, beside `told`, so that it fires once for each message.
    AfterTheReceive,
}

/// Whether an edge answers for what [`packing`]'s `pack` closes on `failed` with.
#[derive(Clone, Copy)]
pub(super) enum Failing {
    /// An edge on `failed` leads to the transform `told`.
    Answered,
    /// Nothing does.
    Unanswered,
}

/// Whether the document of [`waits`] holds what this build does not carry out.
#[derive(Clone, Copy)]
pub(super) enum Guarded {
    /// The edge from the start to `a` holds the guard `true`, and the document holds the receive `asked`.
    BesideReceive,
    /// It holds nothing of the kind.
    No,
}
