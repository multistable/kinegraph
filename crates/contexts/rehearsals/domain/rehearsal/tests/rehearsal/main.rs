// SPDX-License-Identifier: Apache-2.0
//! The reader of a scenario against `docs/spec/scenario.md` §1 and §6: what a scenario's file is read as, and what it is refused for, by the page's five items in their order.
//!
//! The scenarios that the published schema's tests take are the formats' own values, shared with this crate by their files, so the reader is held to read each of them.

extern crate rehearsals as kinegraph_rehearsals;
extern crate runs as kinegraph_runs;

#[cfg(test)]
#[path = "../../../../../../formats/runs/tests/runs/instant_texts.rs"]
#[expect(
    dead_code,
    reason = "the texts are shared; the reader's tests read the given instants among them"
)]
mod instant_texts;
#[cfg(test)]
#[path = "../../../../../../formats/runs/tests/runs/shown/record_values.rs"]
#[expect(
    dead_code,
    reason = "the values are shared; the reader's tests read the scenarios among them"
)]
mod record_values;
#[cfg(test)]
#[path = "../../../../../../formats/rehearsals/tests/rehearsals/rehearsal_values.rs"]
#[expect(
    dead_code,
    reason = "the values are shared; the reader's tests read the scenarios among them"
)]
mod rehearsal_values;
/// The reader, item by item.
mod reader {
    mod document;
    mod file;
    mod named;
    mod stand_ins;
}
/// The rehearsal: a scenario run on the machine with a held clock.
mod rehearse {
    mod aids;
    mod answers;
    mod documents;
    mod expect;
    mod laws;
    mod stops;
}

use kinegraph_rehearsal::{Beside, Fitted, NotRead, fit, read};
use kinegraph_rehearsals::Unfit;
use pointer::Pointer;
use serde_json::{Value, json};

/// Returns the manifest of the effect `shop.refund`: its configuration requires a text `order_id`; `main` emits an object with a text `refund_id`; it states `shop.busy`, with no `details`, and `shop.refused`, whose `details` hold a text `reason`.
#[cfg(test)]
fn refund() -> Value {
    json!({
        "manifest": 1,
        "kind": "shop.refund",
        "version": "1",
        "shape": "effect",
        "description": "Refund an order.",
        "config": {
            "type": "object",
            "properties": {"order_id": {"type": "string"}},
            "required": ["order_id"],
            "additionalProperties": false
        },
        "ports": {"main": {"schema": {
            "type": "object",
            "properties": {"refund_id": {"type": "string"}},
            "required": ["refund_id"]
        }}},
        "failures": {
            "shop.busy": {"description": "The desk is closed."},
            "shop.refused": {
                "description": "The desk refused the refund.",
                "details": {
                    "type": "object",
                    "properties": {"reason": {"type": "string"}},
                    "required": ["reason"]
                }
            }
        }
    })
}

/// Returns the text of the document `returns`: two triggers, `start` and `again`; `start` leads to the effect `refund` of `shop.refund@1`, and `refund` to the transform `after`; `again` leads to the wait `pause`.
#[cfg(test)]
fn returns() -> String {
    json!({
        "kinegraph": 1,
        "name": "returns",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "again", "kind": "on_start@1"},
            {"id": "refund", "kind": "shop.refund@1", "with": {"order_id": "o1"}},
            {"id": "pause", "kind": "wait@1", "with": {"duration_seconds": 60}},
            {"id": "after", "kind": "transform@1", "with": {"value": {"$expr": "steps.refund.output"}}}
        ],
        "edges": [
            {"from": "start", "to": "refund"},
            {"from": "refund", "to": "after"},
            {"from": "again", "to": "pause"}
        ]
    })
    .to_string()
}

/// Returns the text of the lock file that holds `refund`'s manifest alone.
#[cfg(test)]
fn lock_file() -> String {
    json!({"lock": 1, "kinds": [refund()]}).to_string()
}

/// Returns a scenario of `returns` that names its trigger `start`, with `more`'s members beside its own, which they replace where they share a name.
#[cfg(test)]
fn scenario(more: &Value) -> Value {
    let mut scenario = json!({
        "scenario": 1,
        "name": "a refund",
        "document": "returns.json",
        "trigger": "start"
    });
    if let (Some(fields), Some(more)) = (scenario.as_object_mut(), more.as_object()) {
        fields.extend(more.clone());
    }
    scenario
}

/// Returns the pointer that `text` writes; the tests write only pointers that are.
#[cfg(test)]
fn pointer(text: &str) -> Pointer {
    text.parse().unwrap()
}

/// Returns what reading `scenario` and fitting it to `returns`, beside the lock file, comes to.
#[cfg(test)]
fn fitted(scenario: &Value) -> Result<Fitted, NotRead> {
    let lock_file = lock_file();
    let returns = returns();
    fit(
        read(&scenario.to_string())?,
        Beside {
            document: Some(&returns),
            lock_file: Some(&lock_file),
        },
    )
}

/// Returns what the refusal of `scenario`, fitted to `returns`, finds, in its order; none where it fits.
#[cfg(test)]
fn unfit(scenario: &Value) -> Vec<Unfit> {
    match fitted(scenario) {
        Ok(_) => Vec::new(),
        Err(NotRead::Refused(refusal)) => refusal.reasons,
        Err(NotRead::Fault(fault)) => panic!("a fault of the program's own: {fault:?}"),
    }
}
