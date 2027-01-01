// SPDX-License-Identifier: Apache-2.0
//! What a scenario, what a rehearsal gives and a scenario's refusal write, against scenario §1 to §3, §5 and §6.

use graphs::Name;
use kinegraph_rehearsals::{Difference, ExpectedToken};
use kinegraph_runs::Status;
use serde_json::{Value, json};

use crate::record_values;
use crate::rehearsal_values as values;

/// Returns `value` written as JSON.
fn written<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

/// The published schema of what a rehearsal gives.
const REHEARSAL: &str = include_str!("../../../../../contracts/schemas/rehearsal.v1.json");

/// Returns the names of an object's members in the order in which it writes them, which two values that are equal as JSON need not share.
fn members(value: &Value) -> Option<Vec<&str>> {
    value
        .as_object()
        .map(|members| members.keys().map(String::as_str).collect())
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
/// - the arrivals are a message to a receive with no `after_seconds` and no `id`, a message to a process with its tag and id, an answer for each of the four words, `approve` with its comment and no tag, `reject` with a tag and no comment, `again` with neither, and `fail` with a tag, and a stop that holds an empty object;
/// - the expectations are the status `completed`, two tokens, the first with a port and the second with what its payload holds at a pointer, and one receipt.
#[test]
fn a_whole_scenario_writes_each_field_as_the_page_does() {
    let whole = written(&values::whole_scenario());
    assert_eq!(
        members(&whole),
        Some(vec![
            "scenario",
            "name",
            "description",
            "document",
            "space",
            "at",
            "trigger",
            "event",
            "stand_ins",
            "arrivals",
            "expect"
        ])
    );
    assert_eq!(
        whole,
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
                {"after_seconds": 7_200.0, "answer": {"node": "approve", "tag": "[]", "answer": "reject"}},
                {"after_seconds": 10_800.0, "answer": {"node": "refund", "answer": "again"}},
                {"after_seconds": 14_400.0, "answer": {"node": "refund", "tag": "[]", "answer": "fail"}},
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

/// What a rehearsal gives writes how it stopped under `stopped`, with what that way holds: an ended rehearsal and a waiting one what each arrival was answered, the record and the differences; an unanswered one the node, what each arrival was answered, its record and no difference; a refused one the start's refusal, no arrival, no record and no difference (scenario §6).
///
/// Scenario: a rehearsal that ended with three arrivals answered and three differences, one that stopped waiting with one of each, one that stopped unanswered at `refund` with no arrival, and one whose start was refused at `event` are written as JSON.
///
/// Expected behavior:
/// - each writes its members in the order named here;
/// - the first is exactly `stopped`, `scenario`, `arrivals`, `record` and `differences`: `arrivals` lists the verdicts `run_ended`, `violated` with its violation, and `admitted`, each alone beside the violation; a difference of `/expect/status` that found `failed`; one of `/expect/tokens/1` that found a token on `main` whose payload holds `"r2"` at `/refund_id`, and nothing at `/note`, which leads nowhere; and one of `/expect/tokens/2` with no `found`;
/// - the second is exactly the same five members, with the verdict `no_receive` and its difference of `/expect/status`, which found `running`;
/// - the third is exactly `stopped`, `scenario`, `node`, `arrivals`, `record` and `differences`, of which `arrivals` and `differences` are empty;
/// - the fourth is exactly `stopped`, `scenario`, `refusal`, the step `event` with its violation, and `arrivals` and `differences`, which are empty;
/// - each record is the whole record as the runs crate writes it: the ended one's of a failed run, the waiting one's and the unanswered one's of a run that waits for `refund`'s job.
#[test]
fn a_rehearsal_writes_how_it_stopped_with_what_that_way_holds() {
    let [ended, waiting, unanswered, refused] =
        values::rehearsals().map(|rehearsed| written(&rehearsed));
    let [_, failed_run, ..] = record_values::ended_runs();
    let record = written(&record_values::record(failed_run));
    let running = written(&record_values::record(record_values::running_run()));
    let name = "an order that nobody picks is refunded";
    let compared = ["stopped", "scenario", "arrivals", "record", "differences"];

    assert_eq!(
        [&ended, &waiting, &unanswered, &refused].map(members),
        [
            Some(compared.to_vec()),
            Some(compared.to_vec()),
            Some(vec![
                "stopped",
                "scenario",
                "node",
                "arrivals",
                "record",
                "differences"
            ]),
            Some(vec![
                "stopped",
                "scenario",
                "refusal",
                "arrivals",
                "differences"
            ]),
        ]
    );
    assert_eq!(
        ended,
        json!({
            "stopped": "ended",
            "scenario": name,
            "arrivals": [
                {"verdict": "run_ended"},
                {"verdict": "violated", "violation": {"at": "/cents", "expected": "an integer", "found": "string"}},
                {"verdict": "admitted"}
            ],
            "record": record,
            "differences": [
                {"at": "/expect/status", "expected": "completed", "found": "failed"},
                {"at": "/expect/tokens/1", "expected": {"node": "refund", "holds": {"/refund_id": "r1", "/note": "late"}}, "found": {"port": "main", "holds": {"/refund_id": "r2"}}},
                {"at": "/expect/tokens/2", "expected": {"node": "notify"}}
            ]
        })
    );
    assert_eq!(
        waiting,
        json!({
            "stopped": "waiting",
            "scenario": name,
            "arrivals": [{"verdict": "no_receive"}],
            "record": running,
            "differences": [{"at": "/expect/status", "expected": "completed", "found": "running"}]
        })
    );
    assert_eq!(
        unanswered,
        json!({"stopped": "unanswered", "scenario": name, "node": "refund", "arrivals": [], "record": running, "differences": []})
    );
    assert_eq!(
        refused,
        json!({
            "stopped": "refused",
            "scenario": name,
            "refusal": {"step": "event", "violation": {"at": "/cents", "expected": "an integer", "found": "string"}},
            "arrivals": [],
            "differences": []
        })
    );
}

/// A scenario's refusal writes what it finds under `reasons`, each thing by its `reason`, with its pointer into the scenario where it has one, and with the violation or the check's findings where its reason holds them; and it holds what the first item of scenario §6 that the scenario does not meet finds, in the page's order.
///
/// Scenario: the six refusals of the values are written as JSON: of item 1, the file's two findings, and a malformed scenario; of item 2, a document that cannot be read, and one that the check refuses; of items 3 to 5, one with each reason that those items name, and one with no trigger.
///
/// Expected behavior:
/// - each is exactly `{"reasons": […]}`;
/// - `file_refused` holds the check's findings alone, each with its own `at`; `malformed` its violation alone, whose `at` is the place in the scenario;
/// - an item 1's or an item 2's refusal holds one thing;
/// - the refusal of items 3 to 5 holds its things in the order of the scenario's fields: `trigger`, then the stand-ins by their nodes' ids as bytes compare (`desk`, `notify`, `pick`, `refnud`, `refund`, `total`), `refund`'s attempts in their order, then `expect`'s `tokens` and `receipts` in theirs;
/// - `trigger_not_named`'s `at` is the scenario's root, the empty pointer, and it stands where `trigger` would, first;
/// - `document_refused` holds the check's finding; `payload_refused` its violation; `error_refused` a violation only where the details do not pass; each other holds its `at` alone.
#[test]
fn a_refusal_writes_what_the_first_item_that_is_not_met_finds_in_the_page_s_order() {
    let violation = json!({"at": "/cents", "expected": "an integer", "found": "string"});
    assert_eq!(
        values::refusals().map(|refusal| written(&refusal)),
        [
            json!({"reasons": [{"reason": "file_refused", "findings": [
                {"at": "/stand_ins/refund", "rule": "stated_twice", "message": "The key \"refund\" is named a second time in this object."},
                {"at": "/expect/status", "rule": "stated_twice", "message": "The key \"status\" is named a second time in this object."}
            ]}]}),
            json!({"reasons": [
                {"reason": "malformed", "violation": {"at": "/stand_in", "expected": "no key of this name", "found": "object"}}
            ]}),
            json!({"reasons": [{"reason": "document_unreadable", "at": "/document"}]}),
            json!({"reasons": [{"reason": "document_refused", "at": "/document", "findings": [
                {"at": "/nodes/0/kind", "rule": "no_manifest", "message": "The kind `shop.refnud@1` is not in the lock file."}
            ]}]}),
            json!({"reasons": [
                {"reason": "unknown_trigger", "at": "/trigger"},
                {"reason": "unknown_port", "at": "/stand_ins/desk/emits/0/port"},
                {"reason": "error_refused", "at": "/stand_ins/notify/error", "violation": {"at": "/details/name", "expected": "this key, which is required", "found": "missing"}},
                {"reason": "stand_in_of_another_shape", "at": "/stand_ins/pick"},
                {"reason": "unknown_node", "at": "/stand_ins/refnud"},
                {"reason": "error_refused", "at": "/stand_ins/refund/attempts/0/error"},
                {"reason": "payload_refused", "at": "/stand_ins/refund/attempts/1/output", "violation": violation},
                {"reason": "stand_in_not_taken", "at": "/stand_ins/total"},
                {"reason": "unknown_node", "at": "/expect/tokens/0/node"},
                {"reason": "unknown_port", "at": "/expect/tokens/1/port"},
                {"reason": "unknown_edge", "at": "/expect/receipts/0/edge"}
            ]}),
            json!({"reasons": [
                {"reason": "trigger_not_named", "at": ""},
                {"reason": "stand_in_not_taken", "at": "/stand_ins/total"}
            ]}),
        ]
    );
}

/// A difference makes its own `at`, in the form that the published schema states of its case: `/expect/status` of `status`, and an entry under `/expect/tokens` by its index (scenario §6).
///
/// Scenario: the published schema of what a rehearsal gives is read for the `at` of the first two cases of `Difference`: the constant of `status`'s, and the pattern of an entry's, which is `^`, a prefix, and `(0|[1-9][0-9]*)$`; a difference of `status` is made, and a difference of the entries at 0, 3 and 12.
///
/// Expected behavior:
/// - the difference of `status` writes the constant as its `at`;
/// - each difference of an entry writes the prefix and its index, which the pattern takes.
#[test]
fn a_difference_makes_its_own_at_in_the_form_that_the_published_schema_states() {
    let schema: Value = serde_json::from_str(REHEARSAL).unwrap();
    let at = |case: usize| schema.pointer(&format!("/$defs/Difference/anyOf/{case}/properties/at"));
    let status = Difference::status(Status::Completed, Status::Failed);
    assert_eq!(
        at(0).and_then(|at| at.get("const")),
        Some(&written(&status)["at"])
    );
    let prefix = (at(1)
        .and_then(|at| at.get("pattern"))
        .and_then(Value::as_str))
    .and_then(|pattern| pattern.strip_prefix('^'))
    .and_then(|pattern| pattern.strip_suffix("(0|[1-9][0-9]*)$"));
    let entry = ExpectedToken {
        node: Name("notify".to_owned()),
        port: None,
        holds: None,
    };
    for index in [0, 3, 12] {
        let token = written(&Difference::token(index, entry.clone(), None));
        assert_eq!(
            token["at"].as_str().map(str::to_owned),
            prefix.map(|prefix| format!("{prefix}{index}")),
            "{index}"
        );
    }
}
