// SPDX-License-Identifier: Apache-2.0
//! How each reader of the formats reads a whole number written with a zero fraction: as that number, by types §2.6, where "`1` and `1.0` are the same value"; or refused, where a reader is stricter and its head says why.

use access::Space;
use graphs::One;
use kinegraph_output::{Line, ProblemRead};
use kinegraph_runs::{Beat, Command, MaxJobs, Read, Settle, State, Take, TakeReply, WaitSeconds};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::client_values::reads;
use crate::problems::gone;
use crate::values::written;
use crate::worker_values::{JOB, beat, settles, take, take_reply};

/// How a reader is given a value: the text of a line, or the value itself.
type Reader = fn(&Value) -> Option<String>;

/// Returns what serde reads `value` as, written as its debug text, or none where it is refused.
fn read<T: DeserializeOwned + std::fmt::Debug>(value: &Value) -> Option<String> {
    serde_json::from_value::<T>(value.clone())
        .ok()
        .map(|read| format!("{read:?}"))
}

/// Returns the line that `value` writes, as the line's reader reads it, or none where it is refused.
fn line(value: &Value) -> Option<String> {
    Line::read(&value.to_string())
        .ok()
        .map(|read| format!("{read:?}"))
}

/// Returns a refusal of `usage`, as command line §2 writes one, met twice in a session. It holds `attempts` (command line §12), which the line that `line::readers::refusal` writes of a refusal leaves out.
fn refusal() -> Value {
    json!({
        "format_version": 1,
        "ok": false,
        "command": "kinegraph chek",
        "error": {
            "code": "usage",
            "reason": "unknown_leaf",
            "answers": "caller",
            "message": "The invocation names no leaf of the tree.",
            "details": {"words": "chek"},
            "attempts": 2
        },
        "fix": "Name a leaf of the tree.",
        "next_actions": [{"command": "kinegraph describe", "description": "Describe the program."}]
    })
}

/// Returns the command that asks for the first attempt at `refund`'s work, as machine §3 writes it.
fn command() -> Value {
    json!({
        "command": "run",
        "key": r#"[["run-1",["refund",[]]],1]"#,
        "job": JOB,
        "attempt": 1,
        "node": "refund",
        "tag": "[]",
        "kind": "shop.refund",
        "version": "1",
        "config": {"order": "A-1"},
        "secrets": [],
        "timeout_seconds": 60,
        "not_before": "2026-12-21T09:30:00Z",
    })
}

/// Returns a state of a run that holds one open job at its second attempt, as this build writes it.
fn state() -> Value {
    json!({
        "edition": 1,
        "revision": "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        "run": "run-1",
        "space": "shop",
        "started_at": "2026-12-21T09:30:00Z",
        "trigger": "on_order",
        "input": {"order": "A-1"},
        "firings": [],
        "tokens": [],
        "taken": [],
        "jobs": [{
            "key": JOB,
            "node": "refund",
            "tag": "[]",
            "attempt": 2,
            "config": {"amount": 12.5},
            "secrets": []
        }],
        "timers": [],
        "status": "running"
    })
}

/// Returns `value` with the number at `at`, a JSON Pointer, put back as `written`, and as it is where `at` leads nowhere: each row's place is held to hold a whole number before it is read. `schemas::with` sets a member under a parent instead, and fails where it leads nowhere.
fn with(value: &Value, at: &str, written: f64) -> Value {
    let mut value = value.clone();
    if let Some(place) = value.pointer_mut(at) {
        *place = Value::from(written);
    }
    value
}

/// Returns the whole number that `value` holds at `at`, as a double.
fn number_at(value: &Value, at: &str) -> f64 {
    value
        .pointer(at)
        .and_then(Value::as_u64)
        .map_or(f64::NAN, |number| {
            #[expect(
                clippy::cast_precision_loss,
                reason = "each number of the table is small"
            )]
            let number = number as f64;
            number
        })
}

/// Each reader of the formats reads a whole number written with a zero fraction as that number, and the three that are stricter refuse it.
///
/// Scenario: each reader is given a value that it reads, with the whole number at one place written `n`, `n.0` and `n.5`: a line's `attempts`, a problem's `status`, a job's `attempt` in `take`'s reply, `read`'s `after` and `wait_seconds`, a count of jobs and a wait alone, the version 1 alone, which a scenario's version is read as, `take`'s `protocol` and `max_jobs`, and `beat`'s and `settle`'s `protocol` and `attempt`; then a line's `format_version`, a command's `attempt` and `timeout_seconds`, and a state's `edition` and an open job's `attempt`.
///
/// Expected behavior:
/// - each of the first reads `n.0` as it reads `n`, and refuses `n.5`;
/// - each of the stricter reads `n` and refuses `n.0`.
#[test]
fn each_reader_reads_a_zero_fraction_as_the_whole_number_or_says_why_it_does_not() {
    let space: Space = "team-a".parse().unwrap();
    for (reader, value, at, read) in following(&space) {
        assert!(
            value.pointer(at).is_some_and(Value::is_u64),
            "{reader}: {at}"
        );
        let whole = number_at(&value, at);
        let as_written = read(&value);
        assert!(as_written.is_some(), "{reader}: {value}");
        assert_eq!(read(&with(&value, at, whole)), as_written, "{reader}");
        assert_eq!(read(&with(&value, at, whole + 0.5)), None, "{reader}");
    }
    for (reader, value, at, read) in stricter() {
        assert!(
            value.pointer(at).is_some_and(Value::is_u64),
            "{reader}: {at}"
        );
        assert!(read(&value).is_some(), "{reader}: {value}");
        assert_eq!(
            read(&with(&value, at, number_at(&value, at))),
            None,
            "{reader}"
        );
    }
}

/// A reader, a value that it reads, the place of a whole number in it, and how the value is read.
type Row = (&'static str, Value, &'static str, Reader);

/// Returns the readers that follow types §2.6, a job's in `space`, each with a value that it reads and the place of a whole number in it.
fn following(space: &Space) -> [Row; 14] {
    [
        ("a line's `attempts`", refusal(), "/error/attempts", line),
        (
            "a problem's `status`",
            gone(),
            "/status",
            read::<ProblemRead>,
        ),
        (
            "a job's `attempt` in `take`'s reply",
            written(&take_reply(space)),
            "/jobs/0/attempt",
            read::<TakeReply>,
        ),
        (
            "`read`'s `after`",
            written(&reads()[2]),
            "/after",
            read::<Read>,
        ),
        (
            "`read`'s `wait_seconds`",
            written(&reads()[2]),
            "/wait_seconds",
            read::<Read>,
        ),
        ("a count of jobs", json!(100), "", read::<MaxJobs>),
        ("a wait", json!(60), "", read::<WaitSeconds>),
        ("the version 1", json!(1), "", read::<One>),
        (
            "`take`'s `protocol`",
            written(&take()),
            "/protocol",
            read::<Take>,
        ),
        (
            "`take`'s `max_jobs`",
            written(&take()),
            "/max_jobs",
            read::<Take>,
        ),
        (
            "`beat`'s `protocol`",
            written(&beat()),
            "/protocol",
            read::<Beat>,
        ),
        (
            "`settle`'s `protocol`",
            written(&settles()[0]),
            "/protocol",
            read::<Settle>,
        ),
        (
            "`beat`'s `attempt`",
            written(&beat()),
            "/attempt",
            read::<Beat>,
        ),
        (
            "`settle`'s `attempt`",
            written(&settles()[0]),
            "/attempt",
            read::<Settle>,
        ),
    ]
}

/// Returns the readers that are stricter, each named at its head with its reason, with a value that it reads and the place of a whole number in it.
fn stricter() -> [Row; 5] {
    [
        (
            "a line's `format_version`",
            refusal(),
            "/format_version",
            line,
        ),
        (
            "a command's `attempt`",
            command(),
            "/attempt",
            read::<Command>,
        ),
        (
            "a command's `timeout_seconds`",
            command(),
            "/timeout_seconds",
            read::<Command>,
        ),
        ("a state's `edition`", state(), "/edition", read::<State>),
        (
            "an open job's `attempt`",
            state(),
            "/jobs/0/attempt",
            read::<State>,
        ),
    ]
}
