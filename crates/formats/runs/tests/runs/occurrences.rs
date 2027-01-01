// SPDX-License-Identifier: Apache-2.0
//! Each occurrence, written as a literal and read back from it: a start, an attempt that settled with a result and with a failure that were given and with a failure that the engine made, and a timer that fired; and an attempt that settled with nothing. An emission is in `arrivals.rs`, and a message in `messages.rs`.

use std::time::Duration;

use graphs::{ErrorType, Name};
use kinegraph_runs::{
    AttemptKey, Error, Failure, Made, Occurrence, RunId, Settled, Settlement, Started, TimerKey,
};
use serde_json::{Value, json};

use crate::literals::{ATTEMPT, TIMER, read, written};

/// Returns a failure, with the wait that it names where it names one.
fn busy(retry_after_seconds: Option<Duration>) -> Failure {
    Failure {
        error: Error {
            error_type: ErrorType("shop.busy".to_owned()),
            message: "The shop is busy.".to_owned(),
            details: None,
        },
        retryable: true,
        retry_after_seconds,
    }
}

/// Returns the failure that the engine makes of an attempt for which no beat came (worker §4).
fn lost() -> Failure {
    Failure {
        error: Error {
            error_type: ErrorType("attempt.lost".to_owned()),
            message: "No beat came for 90 seconds.".to_owned(),
            details: None,
        },
        retryable: true,
        retry_after_seconds: None,
    }
}

/// Returns each occurrence, with the literal that it is written as, or none where a text in one is not read.
fn literals() -> Option<[(Occurrence, Value); 6]> {
    Some([
        (
            Occurrence::Started(Started {
                run: RunId("run-1".to_owned()),
                trigger: Name("on_order".to_owned()),
                event: json!({"order": "A-1"}),
                input: json!({"order": "A-1", "amount": 12.5}),
                space: "shop".parse().ok()?,
            }),
            json!({
                "occurrence": "started",
                "run": "run-1",
                "trigger": "on_order",
                "event": {"order": "A-1"},
                "input": {"order": "A-1", "amount": 12.5},
                "space": "shop",
            }),
        ),
        (
            Occurrence::AttemptSettled {
                key: AttemptKey(ATTEMPT.to_owned()),
                settlement: Settled::Given(Settlement::Result(json!({"refunded": true}))),
            },
            json!({"occurrence": "attempt_settled", "key": ATTEMPT, "settlement": {"result": {"refunded": true}}}),
        ),
        (
            Occurrence::AttemptSettled {
                key: AttemptKey(ATTEMPT.to_owned()),
                settlement: Settled::Given(Settlement::Failure(busy(Some(Duration::from_millis(
                    1500,
                ))))),
            },
            json!({
                "occurrence": "attempt_settled",
                "key": ATTEMPT,
                "settlement": {"failure": {"type": "shop.busy", "message": "The shop is busy.", "retryable": true, "retry_after_seconds": 1.5}},
            }),
        ),
        (
            Occurrence::AttemptSettled {
                key: AttemptKey(ATTEMPT.to_owned()),
                settlement: Settled::Given(Settlement::Failure(busy(None))),
            },
            json!({
                "occurrence": "attempt_settled",
                "key": ATTEMPT,
                "settlement": {"failure": {"type": "shop.busy", "message": "The shop is busy.", "retryable": true}},
            }),
        ),
        (
            Occurrence::AttemptSettled {
                key: AttemptKey(ATTEMPT.to_owned()),
                settlement: Settled::Made(Made::new(lost()).ok()?),
            },
            json!({
                "occurrence": "attempt_settled",
                "key": ATTEMPT,
                "settlement": {"made": {"type": "attempt.lost", "message": "No beat came for 90 seconds.", "retryable": true}},
            }),
        ),
        (
            Occurrence::TimerFired {
                key: TimerKey(TIMER.to_owned()),
            },
            json!({"occurrence": "timer_fired", "key": TIMER}),
        ),
    ])
}

/// Each occurrence is written as its literal, and its literal is read back as the occurrence.
///
/// Scenario: a start, an attempt that settled with a result, one that settled with a failure that names its wait, one with a failure that names none, one with a failure that the engine made, under `made`, and a timer that fired.
///
/// Expected behavior:
/// - each writes its literal, its kind under `occurrence`, and the run's id under `run` or the key that it names under `key`;
/// - each literal reads back as the occurrence that wrote it, the wait of 1.5 seconds among it, and a wait that is left out as none.
#[test]
fn each_occurrence_is_written_as_its_literal_and_read_back_from_it() {
    for (occurrence, literal) in literals().unwrap() {
        assert_eq!(written(&occurrence), literal);
        assert_eq!(read::<Occurrence>(&literal), Some(occurrence), "{literal}");
    }
}

/// An attempt that settled with nothing is written under the one member `nothing`, which holds null, and is read from that form alone.
///
/// Scenario: an attempt that settled with nothing is written, and its literal read; and the same attempt is read with a settlement that is the text `nothing`, whose `nothing` holds an object of no member, holds a number, and stands beside a result.
///
/// Expected behavior:
/// - it is written as `{"nothing": null}`, and read back from it;
/// - each other is refused.
#[test]
fn an_attempt_that_settled_with_nothing_is_written_as_null_and_read_from_it_alone() {
    let settled = |settlement: Value| json!({"occurrence": "attempt_settled", "key": ATTEMPT, "settlement": settlement});
    let ended = Occurrence::AttemptSettled {
        key: AttemptKey(ATTEMPT.to_owned()),
        settlement: Settled::Nothing,
    };
    let literal = settled(json!({"nothing": null}));

    assert_eq!(written(&ended), literal);
    assert_eq!(read::<Occurrence>(&literal), Some(ended));
    for refused in [
        json!("nothing"),
        json!({"nothing": {}}),
        json!({"nothing": 1}),
        json!({"nothing": null, "result": 1}),
    ] {
        assert_eq!(
            read::<Occurrence>(&settled(refused.clone())),
            None,
            "{refused}"
        );
    }
}

/// An occurrence is read past a member that it does not know, as a build reads what the next version of its store writes.
///
/// Scenario: the literal of a start and that of a failed attempt, each with a member `note` added, at the top and inside the failure.
///
/// Expected behavior:
/// - each reads back as the occurrence that wrote the literal.
#[test]
fn an_occurrence_is_read_past_a_member_that_it_does_not_know() {
    let [
        (started, mut started_literal),
        _,
        (failed, mut failed_literal),
        _,
        _,
        _,
    ] = literals().unwrap();
    started_literal["note"] = json!(1);
    failed_literal["settlement"]["failure"]["note"] = json!(1);
    assert_eq!(read::<Occurrence>(&started_literal), Some(started));
    assert_eq!(read::<Occurrence>(&failed_literal), Some(failed));
}

/// A failure's wait at the most, 2^53 − 1 seconds, is read, written and read back as itself, and one past it is refused (types §2.6).
///
/// Scenario: an attempt settled with a failure whose `retry_after_seconds` is 9007199254740991, read as an occurrence; that occurrence written; what was written read again; and the same attempt settled with a wait of `1e20`.
///
/// Expected behavior:
/// - it is read as the failure with a wait of 2^53 − 1 seconds;
/// - it is written with `retry_after_seconds` of 9007199254740991, a double exactly;
/// - what was written reads back as the same occurrence;
/// - the wait of `1e20` is refused.
#[test]
fn a_wait_at_the_most_is_read_and_written_and_one_past_it_is_refused() {
    let settled = |seconds: f64| {
        json!({
            "occurrence": "attempt_settled",
            "key": ATTEMPT,
            "settlement": {"failure": {"type": "shop.busy", "message": "The shop is busy.", "retryable": true, "retry_after_seconds": seconds}},
        })
    };
    let longest = Occurrence::AttemptSettled {
        key: AttemptKey(ATTEMPT.to_owned()),
        settlement: Settled::Given(Settlement::Failure(busy(Some(Duration::from_secs(
            9_007_199_254_740_991,
        ))))),
    };

    let read_long = read::<Occurrence>(&settled(9_007_199_254_740_991.0));
    let again = written(&longest);

    assert_eq!(read_long, Some(longest.clone()));
    assert_eq!(again, settled(9_007_199_254_740_991.0));
    assert_eq!(read::<Occurrence>(&again), Some(longest));
    assert_eq!(read::<Occurrence>(&settled(1e20)), None);
}

/// A failure's wait is read from the double that JSON's reader takes its numeral to, the nearest one: a numeral is refused where it rounds past the most, 2^53 − 1 (types §2.6), or past the largest double, and taken where it rounds to the most, and one below 0 that rounds to 0 is a wait of no time.
///
/// Scenario: a failure whose `retry_after_seconds` is written `9007199254740991.4`, which rounds to 2^53 − 1; one written `9007199254740991.6`, which rounds to 2^53; one written `1.7976931348623158e308`, which rounds to the largest double; one written `1e309`, past it; and one written `-1e-400`; each read from its text.
///
/// Expected behavior:
/// - the first is read as the failure with a wait of 2^53 − 1 seconds;
/// - the second, the third and the fourth are refused;
/// - the fifth is read as the failure with a wait of no time at all.
#[test]
fn a_wait_is_read_from_the_double_nearest_to_its_numeral() {
    let read = |numeral: &str| {
        let text = format!(
            r#"{{"type": "shop.busy", "message": "The shop is busy.", "retryable": true, "retry_after_seconds": {numeral}}}"#
        );
        serde_json::from_str::<Failure>(&text).ok()
    };

    assert_eq!(
        [
            "9007199254740991.4",
            "9007199254740991.6",
            "1.7976931348623158e308",
            "1e309",
            "-1e-400"
        ]
        .map(read),
        [
            Some(busy(Some(Duration::from_secs(9_007_199_254_740_991)))),
            None,
            None,
            None,
            Some(busy(Some(Duration::ZERO)))
        ]
    );
}

/// An occurrence that is not written as one is refused: a kind that the build does not know, a member that it knows in another shape, a member that it needs and is not there, a settlement with a second member, a wait that no wait is, null where errors §1 leaves a member out, and under `made` a failure that the engine does not make.
///
/// Scenario: each case below, read as an occurrence, beside the start that each of the first is changed from.
///
/// Expected behavior:
/// - the start is read, and each case is refused.
#[test]
fn an_occurrence_that_is_not_written_so_is_refused() {
    let start = json!({"occurrence": "started", "run": "run-1", "trigger": "on_order", "event": null, "input": null, "space": "shop"});
    let failure = json!({"type": "shop.busy", "message": "Busy.", "retryable": true});
    let lost_literal = json!({"type": "attempt.lost", "message": "Lost.", "retryable": true});
    let settled = |settlement: Value| json!({"occurrence": "attempt_settled", "key": ATTEMPT, "settlement": settlement});
    let with = |member: &str, value: Value| {
        let mut failure = failure.clone();
        failure[member] = value;
        settled(json!({"failure": failure}))
    };
    let changed = |member: &str, value: Option<Value>| {
        let mut start = start.clone();
        let members = start.as_object_mut().unwrap();
        match value {
            Some(value) => members.insert(member.to_owned(), value),
            None => members.remove(member),
        };
        start
    };
    assert!(read::<Occurrence>(&start).is_some());
    for (case, refused) in [
        (
            "a kind that the build does not know",
            changed("occurrence", Some(json!("overheard"))),
        ),
        (
            "a run's id that is a number",
            changed("run", Some(json!(1))),
        ),
        (
            "a space that is no space's name",
            changed("space", Some(json!("Shop"))),
        ),
        ("a start with no run's id", changed("run", None)),
        ("a start with no space", changed("space", None)),
        ("a settlement that is a text", settled(json!("result"))),
        ("a settlement with neither", settled(json!({}))),
        (
            "a settlement with both",
            settled(json!({"result": 1, "failure": failure})),
        ),
        (
            "a settlement with a second member that it does not know",
            settled(json!({"result": 1, "note": 1})),
        ),
        (
            "a failure with no type",
            settled(json!({"failure": {"message": "Busy.", "retryable": true}})),
        ),
        ("a wait below 0", with("retry_after_seconds", json!(-1.0))),
        (
            "a wait that is null",
            with("retry_after_seconds", Value::Null),
        ),
        ("details that are null", with("details", Value::Null)),
        (
            "a failure made of a type that a kind states",
            settled(json!({"made": failure})),
        ),
        (
            "a made failure beside a given one",
            settled(json!({"made": lost_literal, "failure": failure})),
        ),
        (
            "a made failure that its row does not let say it may not be tried again",
            settled(
                json!({"made": {"type": "attempt.lost", "message": "Lost.", "retryable": false}}),
            ),
        ),
    ] {
        assert_eq!(read::<Occurrence>(&refused), None, "{case}: {refused}");
    }
}
