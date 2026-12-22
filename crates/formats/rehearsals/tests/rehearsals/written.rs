// SPDX-License-Identifier: Apache-2.0
//! What a scenario, what a rehearsal gives and a scenario's refusal write, against scenario §1 to §3, §5 and §6.

use serde_json::{Value, json};

use crate::record_values;
use crate::rehearsal_values as values;

/// Returns `value` written as JSON.
fn written<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

/// A scenario with only what it needs writes the three fields that the page requires, and leaves out each other.
///
/// Scenario: a scenario with its version, its name and its document alone is written as JSON.
///
/// Expected behavior:
/// - it is exactly `{"scenario": 1, "name": …, "document": "../returns.json"}`.
#[test]
fn a_bare_scenario_writes_the_three_fields_that_it_needs() {
    assert_eq!(
        written(&values::bare_scenario()),
        json!({"scenario": 1, "name": "an order that nobody picks is refunded", "document": "../returns.json"})
    );
}

/// A scenario writes each field that scenario §1 names, its stand-ins by node in each of their three forms (§2), its arrivals in each of their three cases (§3) and its expectations (§5), each as the page writes it.
///
/// Scenario: the scenario that gives every field is written as JSON.
///
/// Expected behavior:
/// - its fields come in the page's order, from `scenario` to `expect`;
/// - `at`, given as `2026-12-22T09:30:00.000+00:00`, is written as the engine writes that instant;
/// - `notify`'s stand-in is one answer, `{"output": …}`; `pick`'s is `emits`, the first emission with no `payload`, the second with every field; `refund`'s is `attempts`, a failure written flat as a worker writes one, then an output;
/// - the arrivals are a message to a receive with no `after_seconds` and no `id`, a message to a process with its tag and id, an answer with its comment and no tag, and a stop that holds an empty object;
/// - the expectations are the status `completed`, two tokens, the first with a port and the second with what its payload holds at a pointer, and one receipt.
#[test]
fn a_whole_scenario_writes_each_field_as_the_page_does() {
    assert_eq!(
        written(&values::whole_scenario()),
        json!({
            "scenario": 1,
            "name": "an order that nobody picks is refunded",
            "description": "A pick that expires is refunded on the second attempt.",
            "document": "../returns.json",
            "space": "north",
            "at": "2026-12-22T09:30:00Z",
            "trigger": "start",
            "event": {"order_id": "o1", "cents": 500},
            "stand_ins": {
                "notify": {"output": {"sent": true}},
                "pick": {"emits": [
                    {"port": "expired", "after_seconds": 259_200.0},
                    {"port": "picked", "payload": {"by": "ana"}, "after_seconds": 0.5}
                ]},
                "refund": {"attempts": [
                    {"error": {"type": "shop.busy", "message": "The desk is closed.", "retryable": true}},
                    {"output": {"refund_id": "r1"}}
                ]}
            },
            "arrivals": [
                {"message": {"receive": "returns", "payload": {"order_id": "o1"}}},
                {"after_seconds": 60.0, "message": {"node": "desk", "tag": "[]", "name": "note", "payload": "call back", "id": "m2"}},
                {"after_seconds": 3_600.0, "answer": {"node": "approve", "answer": "approve", "comment": "fine"}},
                {"after_seconds": 86_400.0, "stop": {}}
            ],
            "expect": {
                "status": "completed",
                "tokens": [
                    {"node": "pick", "port": "expired"},
                    {"node": "refund", "holds": {"/refund_id": "r1"}}
                ],
                "receipts": [{"edge": "tell_desk", "receipt": "delivered"}]
            }
        })
    );
}

/// What a rehearsal gives writes how it stopped under `stopped`, with what that way holds: an ended rehearsal its record and its differences; an unanswered one the node, its record and no difference; a refused one the start's refusal, no record and no difference (scenario §6).
///
/// Scenario: a rehearsal that ended with three differences, one that stopped unanswered at `refund`, and one whose start was refused at `event` are written as JSON.
///
/// Expected behavior:
/// - the first is exactly `stopped`, `scenario`, `record` and `differences`: a difference of `/expect/status` that found `failed`; one of `/expect/tokens/1` that found a token on `main` whose payload holds `"r2"` at `/refund_id`, and nothing at `/note`, which leads nowhere; and one of `/expect/tokens/2` with no `found`;
/// - the second is exactly `stopped`, `scenario`, `node`, `record` and `differences`, which is empty;
/// - the third is exactly `stopped`, `scenario`, `refusal`, the step `event` with its violation, and `differences`, which is empty;
/// - each record is the whole record as the runs crate writes it: the ended one's of a failed run, the unanswered one's of a run that waits for `refund`'s job.
#[test]
fn a_rehearsal_writes_how_it_stopped_with_what_that_way_holds() {
    let [ended, unanswered, refused] = values::rehearsals().map(|rehearsed| written(&rehearsed));
    let [_, failed_run, ..] = record_values::ended_runs();
    let record = written(&record_values::record(failed_run));
    let running = written(&record_values::record(record_values::running_run()));
    let name = "an order that nobody picks is refunded";

    assert_eq!(
        ended,
        json!({
            "stopped": "ended",
            "scenario": name,
            "record": record,
            "differences": [
                {"at": "/expect/status", "expected": "completed", "found": "failed"},
                {"at": "/expect/tokens/1", "expected": {"node": "refund", "holds": {"/refund_id": "r1", "/note": "late"}}, "found": {"port": "main", "holds": {"/refund_id": "r2"}}},
                {"at": "/expect/tokens/2", "expected": {"node": "notify"}}
            ]
        })
    );
    assert_eq!(
        unanswered,
        json!({"stopped": "unanswered", "scenario": name, "node": "refund", "record": running, "differences": []})
    );
    assert_eq!(
        refused,
        json!({
            "stopped": "refused",
            "scenario": name,
            "refusal": {"step": "event", "violation": {"at": "/cents", "expected": "an integer", "found": "string"}},
            "differences": []
        })
    );
}

/// A scenario's refusal writes each thing that does not fit under `reasons`, each by its `reason` with its pointer into the scenario, and with the violation or the check's findings where its reason holds them (scenario §6).
///
/// Scenario: a refusal that holds one thing of each reason that this build writes, and the error of a stand-in twice, once of a type that its node cannot fail with and once with details that do not pass, is written as JSON.
///
/// Expected behavior:
/// - it is exactly `{"reasons": […]}`, in the order of the page's items;
/// - `malformed` holds its violation alone, whose `at` is the place in the scenario;
/// - `document_refused` holds the check's finding; `payload_refused` its violation; `error_refused` a violation only where the details do not pass;
/// - each other holds its `at` alone; `no_trigger`'s is the scenario's root, the empty pointer.
#[test]
fn a_refusal_writes_each_thing_that_does_not_fit_by_its_reason() {
    let violation = json!({"at": "/cents", "expected": "an integer", "found": "string"});
    assert_eq!(
        written(&values::refusal()),
        json!({"reasons": [
            {"reason": "malformed", "violation": {"at": "/stand_in", "expected": "no key of this name", "found": "object"}},
            {"reason": "document_unreadable", "at": "/document"},
            {"reason": "document_refused", "at": "/document", "findings": [
                {"at": "/nodes/0/kind", "message": "The kind `shop.refnud@1` is not in the lock file."}
            ]},
            {"reason": "no_trigger", "at": ""},
            {"reason": "unknown_trigger", "at": "/trigger"},
            {"reason": "unknown_node", "at": "/stand_ins/refnud"},
            {"reason": "stand_in_not_taken", "at": "/stand_ins/total"},
            {"reason": "stand_in_of_another_shape", "at": "/stand_ins/pick"},
            {"reason": "unknown_port", "at": "/stand_ins/desk/emits/0/port"},
            {"reason": "payload_refused", "at": "/stand_ins/refund/attempts/1/output", "violation": violation},
            {"reason": "error_refused", "at": "/stand_ins/refund/attempts/0/error"},
            {"reason": "error_refused", "at": "/stand_ins/notify/error", "violation": {"at": "/details/name", "expected": "this key, which is required", "found": "missing"}},
            {"reason": "unknown_node", "at": "/expect/tokens/0/node"},
            {"reason": "unknown_port", "at": "/expect/tokens/1/port"}
        ]})
    );
}
