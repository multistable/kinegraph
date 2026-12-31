// SPDX-License-Identifier: Apache-2.0
//! Each command, written as a literal and read back from it: an attempt, that a job be told to stop, a timer, and a run's end, completed and failed.

use std::num::NonZeroU32;

use graphs::{ErrorType, KindName, KindVersion, Name};
use kinegraph_runs::{
    Attempt, AttemptKey, Command, Ended, Error, FinishKey, JobKey, SecretRead, Tag, TimerKey,
};
use pointer::Pointer;
use serde_json::{Map, Value, json};

use crate::literals::{ATTEMPT, FINISH, TIMER, read, written};
use crate::worker::values::JOB;

/// Returns a first attempt at a refund, with its configuration and its one read of a secret, or none where a text in it is not read.
fn attempt() -> Option<Attempt> {
    let config = json!({"order": "A-1", "key": null}).as_object().cloned()?;
    Some(Attempt {
        key: AttemptKey(ATTEMPT.to_owned()),
        job: JobKey(JOB.to_owned()),
        attempt: NonZeroU32::MIN,
        node: Name("refund".to_owned()),
        tag: Tag("[]".to_owned()),
        kind: KindName("shop.refund".to_owned()),
        version: KindVersion("1".to_owned()),
        config,
        secrets: vec![SecretRead::new(
            "shop_key".parse().ok()?,
            Pointer::root().key("key"),
        )?],
        timeout_seconds: NonZeroU32::new(60)?,
        not_before: "2026-12-21T09:30:00Z".parse().ok()?,
    })
}

/// Returns each command, with the literal that it is written as, or none where a text in one is not read.
fn literals() -> Option<[(Command, Value); 6]> {
    let mut details = Map::new();
    details.insert("nodes".to_owned(), json!(["refund"]));
    Some([
        (
            Command::Run(attempt()?),
            json!({
                "command": "run",
                "key": ATTEMPT,
                "job": JOB,
                "attempt": 1,
                "node": "refund",
                "tag": "[]",
                "kind": "shop.refund",
                "version": "1",
                "config": {"order": "A-1", "key": null},
                "secrets": [{"name": "shop_key", "at": "/key"}],
                "timeout_seconds": 60,
                "not_before": "2026-12-21T09:30:00Z",
            }),
        ),
        (
            Command::SetTimer {
                key: TimerKey(TIMER.to_owned()),
                at: "2026-12-21T10:30:00.5Z".parse().ok()?,
            },
            json!({"command": "set_timer", "key": TIMER, "at": "2026-12-21T10:30:00.5Z"}),
        ),
        (
            Command::Finish {
                key: FinishKey(FINISH.to_owned()),
                ended: Ended::Completed {
                    output: json!({"refunded": true}),
                },
            },
            json!({"command": "finish", "key": FINISH, "ended": {"status": "completed", "output": {"refunded": true}}}),
        ),
        (
            Command::Finish {
                key: FinishKey(FINISH.to_owned()),
                ended: Ended::Failed {
                    error: Error {
                        error_type: ErrorType("run.unanswered_failure".to_owned()),
                        message: "A firing failed, and nothing answered for it.".to_owned(),
                        details: Some(details),
                    },
                },
            },
            json!({
                "command": "finish",
                "key": FINISH,
                "ended": {
                    "status": "failed",
                    "error": {"type": "run.unanswered_failure", "message": "A firing failed, and nothing answered for it.", "details": {"nodes": ["refund"]}},
                },
            }),
        ),
        (
            Command::Finish {
                key: FinishKey(FINISH.to_owned()),
                ended: Ended::Cancelled,
            },
            json!({"command": "finish", "key": FINISH, "ended": {"status": "cancelled"}}),
        ),
        (
            Command::Cancel {
                key: JobKey(JOB.to_owned()),
            },
            json!({"command": "cancel", "key": JOB}),
        ),
    ])
}

/// Each command is written as its literal, and its literal is read back as the command.
///
/// Scenario: a first attempt at a refund that reads one secret, a timer that ends at an instant with a fraction, a run's end that completed with its output, one that failed with its error and its details, one that was cancelled, and that the refund's job be told to stop.
///
/// Expected behavior:
/// - each writes its literal, its name under `command` and its key under `key`, and a run's end its status under `ended`;
/// - each literal reads back as the command that wrote it.
#[test]
fn each_command_is_written_as_its_literal_and_read_back_from_it() {
    for (command, literal) in literals().unwrap() {
        assert_eq!(written(&command), literal);
        assert_eq!(read::<Command>(&literal), Some(command), "{literal}");
    }
}

/// A command is read past a member that it does not know, as a build reads what the next version of its store writes.
///
/// Scenario: each literal, with a member `note` added: to an attempt, at the top and inside its read of a secret; to a timer; to a completed run's end, at the top and inside how it ended; to a failed one, inside its error; to a cancelled one, inside how it ended; and to the command that a job be told to stop.
///
/// Expected behavior:
/// - each reads back as the command that wrote the literal.
#[test]
fn a_command_is_read_past_a_member_that_it_does_not_know() {
    let [
        (attempt, mut attempt_literal),
        (timer, mut timer_literal),
        (completed, mut completed_literal),
        (failed, mut failed_literal),
        (cancelled, mut cancelled_literal),
        (stopped, mut stopped_literal),
    ] = literals().unwrap();
    attempt_literal["note"] = json!(1);
    attempt_literal["secrets"][0]["note"] = json!(1);
    timer_literal["note"] = json!(1);
    completed_literal["note"] = json!(1);
    completed_literal["ended"]["note"] = json!(1);
    failed_literal["ended"]["error"]["note"] = json!(1);
    cancelled_literal["ended"]["note"] = json!(1);
    stopped_literal["note"] = json!(1);
    for (command, literal) in [
        (attempt, attempt_literal),
        (timer, timer_literal),
        (completed, completed_literal),
        (failed, failed_literal),
        (cancelled, cancelled_literal),
        (stopped, stopped_literal),
    ] {
        assert_eq!(read::<Command>(&literal), Some(command), "{literal}");
    }
}

/// A command that is not written as one is refused: a command that the build does not know, a member that it knows in another shape, a member that it needs and is not there, and a number or a name that its type refuses.
///
/// Scenario: each case below, read as a command, the first of them changed from the literal of an attempt.
///
/// Expected behavior:
/// - each is refused.
#[test]
fn a_command_that_is_not_written_so_is_refused() {
    let [(_, attempt), _, _, _, _, _] = literals().unwrap();
    let changed = |member: &str, value: Option<Value>| {
        let mut attempt = attempt.clone();
        let members = attempt.as_object_mut().unwrap();
        match value {
            Some(value) => members.insert(member.to_owned(), value),
            None => members.remove(member),
        };
        attempt
    };
    let mut bad_secret = attempt.clone();
    bad_secret["secrets"][0]["name"] = json!("Shop_Key");
    for (case, refused) in [
        (
            "a command that the build does not know",
            changed("command", Some(json!("start_run"))),
        ),
        (
            "a job to be told to stop, with no key",
            json!({"command": "cancel"}),
        ),
        (
            "a time to take that is text",
            changed("timeout_seconds", Some(json!("60"))),
        ),
        (
            "an attempt with no instant to wait for",
            changed("not_before", None),
        ),
        ("an attempt with no key", changed("key", None)),
        ("an attempt numbered 0", changed("attempt", Some(json!(0)))),
        (
            "an attempt that may take 0 seconds",
            changed("timeout_seconds", Some(json!(0))),
        ),
        ("a secret that is no secret's name", bad_secret),
        (
            "a timer whose instant has an offset",
            json!({"command": "set_timer", "key": TIMER, "at": "2026-12-21T10:30:00+00:00"}),
        ),
        (
            "an end whose status is not one",
            json!({"command": "finish", "key": FINISH, "ended": {"status": "terminated", "output": {"refunded": false}}}),
        ),
        (
            "a failed end with no error",
            json!({"command": "finish", "key": FINISH, "ended": {"status": "failed"}}),
        ),
    ] {
        assert_eq!(read::<Command>(&refused), None, "{case}: {refused}");
    }
}
