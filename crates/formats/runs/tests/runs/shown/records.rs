// SPDX-License-Identifier: Apache-2.0
//! What a run's record and a start's refusal write, against record §2 and starts §2.

use found::Found;
use kinegraph_runs::record::{Record, Status};
use kinegraph_runs::{StartKey, StartRefusal, StartStep, Violation};
use pointer::Pointer;
use serde_json::{Value, json};

use super::record_values::{self as values, JOB};
use crate::literals::written;

/// The run's own fields of a running run write each member that record §2.1 names and this build has, its status as `running`, and what is open as a job and a timer, each told apart by `open`.
///
/// Scenario: the run's own fields of a run that is running, started by `rehearsal` with the key `order-42` and the label `team` of `billing`, and waits for `refund`'s job and `pause`'s timer, are written as JSON.
///
/// Expected behavior:
/// - they are exactly the run's id, the workflow, the revision, the edition 1, the status `running` written by `machine`, the trigger, `started_by`, the key, the labels as an object of names with their texts, the input, `started_at`, `open` and `changed`, 3;
/// - the job names its firing by `node` and `tag`, its key, its node's kind and version in `kind`, and `handed_out`; the timer names its firing, its key, its `name` and its `at`.
#[test]
fn a_running_run_writes_its_own_fields_and_what_is_open() {
    assert_eq!(
        written(&values::running_run()),
        json!({
            "run": "rehearsal",
            "workflow": "refunds",
            "revision": format!("sha256:{}", "a".repeat(64)),
            "edition": 1,
            "status": "running",
            "written_by": "machine",
            "trigger": "start",
            "started_by": "rehearsal",
            "key": "order-42",
            "labels": {"team": "billing"},
            "input": {"cents": 150},
            "started_at": "2026-12-22T09:30:00Z",
            "open": [
                {"open": "job", "node": "refund", "tag": "[]", "key": JOB, "kind": "shop.refund@1", "handed_out": false},
                {"open": "timer", "node": "pause", "tag": "[]", "key": r#"["rehearsal",["pause",[]],"wait",1]"#, "name": "wait", "at": "2026-12-22T10:30:00Z"}
            ],
            "changed": 3
        })
    );
}

/// A run that ended writes what its ending holds beside its status, and a run with no key, no principal that started it and no label leaves each out, never writing null.
///
/// Scenario: the run's own fields of a run that completed, of one that failed, of one that was cancelled, and of one that completed with no key, no `started_by` and no label, are written as JSON.
///
/// Expected behavior:
/// - the completed run writes `status` `completed`, its `output` and its `ended_at`, and no `error`;
/// - the failed run writes `status` `failed`, its `error` and its `ended_at`, and no `output`;
/// - the cancelled run writes `status` `cancelled` and its `ended_at`, and neither `output` nor `error`;
/// - the fourth has no member `key`, no member `started_by` and no member `labels`.
#[test]
fn an_ended_run_writes_what_its_ending_holds_and_leaves_out_what_it_has_not() {
    let [completed, failed, cancelled, bare] = values::ended_runs().map(|run| written(&run));
    let ended_at = json!("2026-12-22T09:31:00Z");

    assert_eq!(completed["status"], "completed");
    assert_eq!(completed["output"], json!({"refunded": true}));
    assert_eq!(completed["ended_at"], ended_at);
    assert_eq!(completed.get("error"), None);
    assert_eq!(failed["status"], "failed");
    assert_eq!(
        failed["error"],
        json!({"type": "run.unanswered_failure", "message": "a firing failed"})
    );
    assert_eq!(failed["ended_at"], ended_at);
    assert_eq!(failed.get("output"), None);
    assert_eq!(cancelled["status"], "cancelled");
    assert_eq!(cancelled["ended_at"], ended_at);
    assert_eq!(
        (cancelled.get("output"), cancelled.get("error")),
        (None, None)
    );
    assert_eq!(
        (bare.get("key"), bare.get("started_by"), bare.get("labels")),
        (None, None, None)
    );
}

/// A run whose first step is not made writes the status `pending`, and leaves its edition out, which it has from its first step on (record §2.1, versions §2).
///
/// Scenario: the run's own fields of a run whose start is kept, and whose first step is not made, are written as JSON.
///
/// Expected behavior:
/// - they write `status` `pending`, written by `machine`, and an empty `open`;
/// - they have no member `edition`, and none of what an ending holds: `output`, `error` and `ended_at`.
#[test]
fn a_pending_run_writes_no_edition_and_nothing_of_an_ending() {
    let pending = written(&values::run(Status::Pending, Vec::new()));

    assert_eq!(
        (&pending["status"], &pending["written_by"], &pending["open"]),
        (&json!("pending"), &json!("machine"), &json!([]))
    );
    assert_eq!(
        (
            pending.get("edition"),
            pending.get("output"),
            pending.get("error"),
            pending.get("ended_at")
        ),
        (None, None, None, None)
    );
}

/// A firing writes its node, its tag, its phase with what that phase holds, its work where it has some, and the number of the write that last changed it.
///
/// Scenario: a firing of each of the seven phases is written as JSON: pending; running with its first attempt open; succeeded on `main` after an attempt that failed with a wait and one that ended; failed; skipped; upstream failed; and cancelled, once after it had started and once before.
///
/// Expected behavior:
/// - the pending, the skipped and the upstream-failed firings are exactly their node, tag, phase and `changed`;
/// - the running firing writes `started_at`, its configuration with the secret's position null, the read of the secret, and its attempt with its `ready_at` and no `worker`, `handed_out_at`, `ended_at` or `failure`;
/// - the succeeded firing is exactly its node, tag, `phase`, `ports`, `started_at`, `ended_at`, its configuration, the read of the secret, the failed attempt with its worker, its instants, its failure and its wait, the second with its worker and its instants, and `changed`;
/// - each attempt writes its members in the order `attempt`, `worker`, `ready_at`, `handed_out_at`, `ended_at`, `failure`;
/// - the failed firing writes its `error`, `started_at` and `ended_at`, and no work;
/// - the firing that was cancelled after it had started is exactly its node, tag, `phase`, `started_at`, `ended_at` and `changed`, and the one that was cancelled before it had has no member `started_at`.
#[test]
fn a_firing_writes_its_phase_with_what_the_phase_holds_and_its_work() {
    let [
        pending,
        running,
        succeeded,
        failed,
        skipped,
        upstream,
        stopped,
        never_started,
    ] = values::firings().map(|firing| written(&firing));
    let started_at = "2026-12-22T09:30:00Z";
    let work = |attempts| json!({"config": {"order": "o1", "token": null}, "secrets": [{"name": "refund_token", "at": "/token"}], "attempts": attempts});

    for (bare, node, phase) in [
        (pending, "pause", "pending"),
        (skipped, "notify", "skipped"),
        (upstream, "receipt", "upstream_failed"),
    ] {
        assert_eq!(
            bare,
            json!({"node": node, "tag": "[]", "phase": phase, "changed": 2})
        );
    }
    let with_work = |firing: Value, attempts: Value| {
        let mut whole = firing;
        if let (Some(whole), Some(work)) = (whole.as_object_mut(), work(attempts).as_object()) {
            whole.extend(work.clone());
        }
        whole
    };
    assert_eq!(
        running,
        with_work(
            json!({"node": "refund", "tag": "[]", "phase": "running", "started_at": started_at, "changed": 2}),
            json!([{"attempt": 1, "ready_at": started_at}])
        )
    );
    assert_eq!(
        succeeded,
        with_work(
            json!({"node": "refund", "tag": "[]", "phase": "succeeded", "ports": ["main"], "started_at": started_at, "ended_at": "2026-12-22T09:30:05.5Z", "changed": 2}),
            json!([
                {"attempt": 1, "worker": {"name": "w1", "build": "b1"}, "ready_at": started_at, "handed_out_at": "2026-12-22T09:30:00.25Z", "ended_at": "2026-12-22T09:30:01Z", "failure": {"type": "shop.busy", "message": "the shop is busy", "retryable": true, "retry_after_seconds": 2.0}},
                {"attempt": 2, "worker": {"name": "w2", "build": "b1"}, "ready_at": "2026-12-22T09:30:03Z", "handed_out_at": "2026-12-22T09:30:04Z", "ended_at": "2026-12-22T09:30:05.5Z"}
            ])
        )
    );
    assert_eq!(
        failed,
        json!({"node": "total", "tag": "[]", "phase": "failed", "error": {"type": "expression.failed", "message": "an expression failed"}, "started_at": started_at, "ended_at": started_at, "changed": 2})
    );
    assert_eq!(
        stopped,
        json!({"node": "pause", "tag": "[]", "phase": "cancelled", "started_at": started_at, "ended_at": "2026-12-22T09:30:05.5Z", "changed": 2})
    );
    assert_eq!(
        never_started,
        json!({"node": "notify", "tag": "[]", "phase": "cancelled", "ended_at": "2026-12-22T09:30:05.5Z", "changed": 2})
    );
    let attempts = values::firings().map(|firing| {
        (firing.work.iter())
            .flat_map(|work| {
                work.attempts
                    .iter()
                    .map(|attempt| serde_json::to_string(attempt).unwrap())
            })
            .collect::<Vec<_>>()
    });
    assert_eq!(
        attempts[1..3].concat(),
        [
            r#"{"attempt":1,"ready_at":"2026-12-22T09:30:00Z"}"#,
            r#"{"attempt":1,"worker":{"name":"w1","build":"b1"},"ready_at":"2026-12-22T09:30:00Z","handed_out_at":"2026-12-22T09:30:00.25Z","ended_at":"2026-12-22T09:30:01Z","failure":{"type":"shop.busy","message":"the shop is busy","retryable":true,"retry_after_seconds":2.0}}"#,
            r#"{"attempt":2,"worker":{"name":"w2","build":"b1"},"ready_at":"2026-12-22T09:30:03Z","handed_out_at":"2026-12-22T09:30:04Z","ended_at":"2026-12-22T09:30:05.5Z"}"#
        ]
    );
}

/// A token writes each member of record §2.4, its id as the text that it was made from.
///
/// Scenario: the token that `total` emitted on `main` is written as JSON.
///
/// Expected behavior:
/// - it is exactly its id, node, tag, port, payload, `at` and `changed`.
#[test]
fn a_token_writes_its_id_its_firing_its_port_and_its_payload() {
    assert_eq!(
        written(&values::token()),
        json!({"id": r#"[["total",[]],"main"]"#, "node": "total", "tag": "[]", "port": "main", "payload": {"value": 300}, "at": "2026-12-22T09:30:00Z", "changed": 2})
    );
}

/// A whole record writes its number and its parts, as `read` writes one (API §7.1): the run's own fields under `run`, and each firing, each token and each message in its list, each part as it writes alone, and a list of none as `[]`.
///
/// Scenario: the record at the number 3 of a running run, with a pending firing, a running one, one token and no message, is written as JSON; and with a message.
///
/// Expected behavior:
/// - it is exactly `number`, 3, `run`, `firings`, `tokens` and `messages`, in that order;
/// - `run`, each firing, the token and the message are what each writes alone, and `messages` is `[]` where there is none.
#[test]
fn a_whole_record_writes_its_number_and_its_parts() {
    let run = values::running_run();
    let [pending, running, ..] = values::firings();
    let record = written(&values::record(run.clone()));

    assert_eq!(
        record
            .as_object()
            .map(|members| members.keys().cloned().collect::<Vec<_>>()),
        Some(
            ["number", "run", "firings", "tokens", "messages"]
                .map(str::to_owned)
                .to_vec()
        )
    );
    assert_eq!(record["number"], json!(3));
    assert_eq!(record["run"], written(&run));
    assert_eq!(
        record["firings"],
        json!([written(&pending), written(&running)])
    );
    assert_eq!(record["tokens"], json!([written(&values::token())]));
    assert_eq!(record["messages"], json!([]));
    let [message, ..] = values::messages();
    let told = Record {
        messages: vec![message.clone()],
        ..values::record(run)
    };
    assert_eq!(written(&told)["messages"], json!([written(&message)]));
}

/// Returns a start's refusal at each step: the workflow's, with no violation, and each other's with a violation at the top of what it judged.
fn refusals() -> [StartRefusal; 3] {
    let violation = Some(Violation {
        at: Pointer::root().key("cents"),
        expected: "\"type\": \"integer\"".to_owned(),
        found: Found::String,
    });
    [
        StartRefusal {
            step: StartStep::Workflow,
            violation: None,
        },
        StartRefusal {
            step: StartStep::Event,
            violation: violation.clone(),
        },
        StartRefusal {
            step: StartStep::Input,
            violation,
        },
    ]
}

/// A start's refusal writes the step that refused it by the name that starts §2 gives the step, and the violation where there is one.
///
/// Scenario: a refusal at each of the three steps that this build's judging gives is written as JSON, the workflow's with no violation.
///
/// Expected behavior:
/// - the first is `{"step": "workflow"}`, with no member `violation`;
/// - the others name `event` and `input`, in that order, each with its violation.
#[test]
fn a_start_s_refusal_writes_its_step_and_its_violation() {
    let [workflow, event, input] = refusals().map(|refusal| written(&refusal));
    let violation = json!({"at": "/cents", "expected": "\"type\": \"integer\"", "found": "string"});

    assert_eq!(workflow, json!({"step": "workflow"}));
    for (refusal, step) in [(event, "event"), (input, "input")] {
        assert_eq!(refusal, json!({"step": step, "violation": violation}));
    }
}

/// A start's key is a text of at least one character: an empty text makes none, and a key writes the text that it was made from.
///
/// Scenario: a key is made of `order-42` and of the empty text.
///
/// Expected behavior:
/// - the first writes `"order-42"`;
/// - the second is none.
#[test]
fn a_start_s_key_is_a_text_of_at_least_one_character() {
    assert_eq!(
        StartKey::new("order-42".to_owned()).map(|key| written(&key)),
        Some(json!("order-42"))
    );
    assert_eq!(StartKey::new(String::new()), None);
}
