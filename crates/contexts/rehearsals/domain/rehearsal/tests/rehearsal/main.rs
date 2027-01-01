// SPDX-License-Identifier: Apache-2.0
//! The reader of a scenario against `docs/spec/scenario.md` §1 and §6: what a scenario's file is read as, and what it is refused for, by the page's five items in their order; and the rehearsal on the machine with a held clock (scenario §4, §6, §7), with the runners' suite run over it (foundations L13).
//!
//! The scenarios that the published schema's tests take are the formats' own values, shared with this crate by their files, so the reader is held to read each of them. The thin workflow and the manifest of `shop.refund` are the runners' suite's, taken from its cases.

extern crate rehearsals as kinegraph_rehearsals;
extern crate runs as kinegraph_runs;

#[cfg(test)]
#[path = "../../../../../../formats/graphs/tests/graphs/instants/texts.rs"]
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
    mod emissions;
    mod file;
    mod named;
    mod stand_ins;
}
/// The rehearsal: a scenario run on the machine with a held clock.
mod rehearse {
    mod aids;
    mod answers;
    mod arrivals;
    mod documents;
    mod expect;
    mod laws;
    mod mounted;
    mod steps;
    mod stops;
}
/// The runners' suite, run over the rehearsal.
mod runners;

use kinegraph_rehearsal::{Beside, Fitted, NotRead, fit, read};
use kinegraph_rehearsals::Unfit;
use kinegraph_runs::{Settled, Settlement};
use pointer::Pointer;
use serde_json::{Value, json};

/// Returns the runners' suite's case named `name`; the tests name only cases that it has.
#[cfg(test)]
fn case(name: &str) -> runner::Case {
    runner::case(name).unwrap_or_else(|| panic!("the runners' suite has no case named {name}"))
}

/// Returns the stand-in's answer that settles an attempt as `settled` does (scenario §2): its output where it succeeded, and its failure as its `error` where it failed, one that the engine made among them, which the rehearsal takes as made by its type.
#[cfg(test)]
fn answer(settled: &Settled) -> Value {
    match settled {
        Settled::Given(Settlement::Result(output)) => json!({"output": output}),
        Settled::Given(Settlement::Failure(failure)) => json!({"error": failure}),
        Settled::Made(made) => json!({"error": made}),
        Settled::Nothing => {
            panic!("an attempt at an effect's work settles with a result or a failure")
        }
    }
}

/// Returns the manifest of the effect `shop.refund`, as the runners' suite's cases have it beside the thin workflow.
#[cfg(test)]
fn refund() -> Value {
    serde_json::from_str(case("thin_big").manifests[0]).unwrap()
}

/// Returns the manifest of the mounted process `shop.pack`, with no example: it closes on `packed`, with the number of an order's `boxes`, or on `lost`, with any object; and it states two failures, `shop.busy`, with no details, and `shop.no_box`, whose details are the order's `size`, a text.
#[cfg(test)]
fn pack() -> Value {
    json!({
        "manifest": 1,
        "kind": "shop.pack",
        "version": "1",
        "shape": "process",
        "description": "Pack an order.",
        "config": {"type": "object", "additionalProperties": false},
        "ports": {
            "lost": {"closes": true, "schema": {"type": "object"}},
            "packed": {"closes": true, "schema": {
                "type": "object",
                "properties": {"boxes": {"type": "integer"}},
                "required": ["boxes"]
            }}
        },
        "failures": {
            "shop.busy": {"description": "The bench is taken."},
            "shop.no_box": {"description": "No box holds the order.", "details": {
                "type": "object",
                "properties": {"size": {"type": "string"}},
                "required": ["size"],
                "additionalProperties": false
            }}
        },
        "runner": "temporal",
        "timeout_seconds": 60
    })
}

/// Returns the text of a document of a start and `pack`, a node of the mounted process `shop.pack@1`, after it.
#[cfg(test)]
fn packing() -> String {
    json!({
        "kinegraph": 1,
        "name": "packing",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "pack", "kind": "shop.pack@1"}
        ],
        "edges": [{"from": "start", "to": "pack"}]
    })
    .to_string()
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
