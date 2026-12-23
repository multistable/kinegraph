// SPDX-License-Identifier: Apache-2.0
//! What the rehearsal's tests rehearse: the thin workflow and a document of two waits, the manifest of `shop.refund` with an example or none, a scenario of either, and readers of what a rehearsal gives.

use kinegraph_rehearsal::{NotRead, rehearse};
use kinegraph_rehearsals::Rehearsed;
use serde_json::{Value, json};

use crate::{Beside, Fitted, fit, read};

/// The instant at which a run starts where a scenario names none (scenario §1).
pub(super) const START: &str = "2000-01-01T00:00:00Z";

/// Returns the manifest of the effect `shop.refund`, as the reader's tests have it, with its retry, 3 attempts and a first wait of 1.5 seconds that doubles, and with an example whose output holds the `refund_id` `r0` where `example` says so.
#[cfg(test)]
pub(super) fn refund(example: Example) -> Value {
    let mut manifest = crate::refund();
    if let Some(fields) = manifest.as_object_mut() {
        fields.insert(
            "retry".to_owned(),
            json!({"attempts": 3, "first_seconds": 1.5, "factor": 2}),
        );
        if let Example::Given = example {
            fields.insert(
                "examples".to_owned(),
                json!([{"with": {"order_id": "o1"}, "port": "main", "output": {"refund_id": "r0"}}]),
            );
        }
    }
    manifest
}

/// Returns the text of the document `thin`, the thin workflow: a start; a transform `shape` that reads the input's `cents`; a switch `route` that makes `big` active where they are more than 100, and else its default `small`; the effect `refund` of `shop.refund@1` on `big`; and the wait `pause` of 30 days on `small`. The run's output is `{"done": true}`, and its input holds `cents`.
#[cfg(test)]
pub(super) fn thin() -> String {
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

/// Returns the text of a document of a start and two waits after it, `a` of `a_seconds` and `b` of `b_seconds`, in that order, the edge from the start to `b` holding a guard where `guarded` says so, and the output `{"done": true}`.
#[cfg(test)]
pub(super) fn waits(a_seconds: u32, b_seconds: u32, guarded: Guarded) -> String {
    let mut to_b = json!({"from": "start", "to": "b"});
    if let (Guarded::Yes, Some(edge)) = (guarded, to_b.as_object_mut()) {
        edge.insert("when".to_owned(), json!({"$expr": "true"}));
    }
    let edges = vec![json!({"from": "start", "to": "a"}), to_b];
    json!({
        "kinegraph": 1,
        "name": "waits",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "a", "kind": "wait@1", "with": {"duration_seconds": a_seconds}},
            {"id": "b", "kind": "wait@1", "with": {"duration_seconds": b_seconds}}
        ],
        "edges": edges,
        "output": {"done": true}
    })
    .to_string()
}

/// Whether the manifest of `shop.refund` holds an example.
#[derive(Clone, Copy)]
pub(super) enum Example {
    /// It holds one, whose output holds the `refund_id` `r0`.
    Given,
    /// It holds none.
    None,
}

/// Whether the edge from the start to `b` of [`waits`] holds a guard.
#[derive(Clone, Copy)]
pub(super) enum Guarded {
    /// It holds the guard `true`.
    Yes,
    /// It holds none.
    No,
}

/// Returns a scenario named `a rehearsal` of the document at `returns.json`, with `more`'s members beside its own.
#[cfg(test)]
pub(super) fn scenario(more: &Value) -> Value {
    let mut scenario = json!({"scenario": 1, "name": "a rehearsal", "document": "returns.json"});
    if let (Some(fields), Some(more)) = (scenario.as_object_mut(), more.as_object()) {
        fields.extend(more.clone());
    }
    scenario
}

/// Returns `scenario` read and fitted to `document`, beside a lock file that holds `shop.refund`'s manifest, with an example where `example` says so.
#[cfg(test)]
pub(super) fn fitted_to(document: &str, example: Example, scenario: &Value) -> Fitted {
    let lock_file = json!({"lock": 1, "kinds": [refund(example)]}).to_string();
    let fitted: Result<Fitted, NotRead> = read(&scenario.to_string()).and_then(|read| {
        fit(
            read,
            Beside {
                document: Some(document),
                lock_file: Some(&lock_file),
            },
        )
    });
    fitted.unwrap()
}

/// Returns what rehearsing `more`, a scenario of `thin`, beside the lock file with no example, gives.
#[cfg(test)]
pub(super) fn rehearsed(more: &Value) -> Rehearsed {
    rehearse(&fitted_to(&thin(), Example::None, &scenario(more))).unwrap()
}

/// Returns the record of a rehearsal that stopped as `ended` or `unanswered`, as a value.
#[cfg(test)]
pub(super) fn record_of(rehearsed: &Rehearsed) -> Value {
    match rehearsed {
        Rehearsed::Ended {
            scenario: _,
            record,
            differences: _,
        }
        | Rehearsed::Unanswered {
            scenario: _,
            node: _,
            record,
            differences: _,
        } => serde_json::to_value(record).unwrap(),
        Rehearsed::Refused {
            scenario: _,
            refusal: _,
            differences: _,
        } => panic!("a refused start has no record"),
    }
}

/// Returns the attempts at `node`'s work that `record` holds, as values.
#[cfg(test)]
pub(super) fn attempts(record: &Value, node: &str) -> Vec<Value> {
    let firings = record["firings"].as_array().unwrap();
    let firing = firings
        .iter()
        .find(|firing| firing["node"] == node)
        .unwrap();
    firing["attempts"].as_array().unwrap().clone()
}

/// Returns the node and the port of each token that `record` holds, in its order.
#[cfg(test)]
pub(super) fn tokens(record: &Value) -> Vec<(String, String)> {
    (record["tokens"].as_array().unwrap().iter())
        .map(|token| {
            (
                token["node"].as_str().unwrap().to_owned(),
                token["port"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}
