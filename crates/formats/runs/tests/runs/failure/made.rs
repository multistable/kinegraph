// SPDX-License-Identifier: Apache-2.0
//! A failure that the engine made of an attempt (machine §2, errors §3.1): which error types it may hold, with which details, the violation that it gives, and what it says of another attempt; that it is read through the one function that judges it; and the three that the engine makes of an attempt past one of its limits.

use std::time::Duration;

use graphs::{EngineErrorType, ErrorType};
use kinegraph_runs::{
    Error, Failure, Found, LOST_AFTER, LimitFailure, Made, NotMade, Pointer, Violation,
};
use serde_json::{Map, Value, json};

use crate::literals::read;

/// What a failure says of another attempt: that it could help, that it could help after the wait that it names, or that it could not.
#[derive(Clone, Copy, Debug)]
enum Again {
    May,
    After(Duration),
    MayNot,
}

/// Returns a failure of `error_type` with `details`, saying of another attempt what `again` says.
fn failure(error_type: &str, details: Option<Map<String, Value>>, again: Again) -> Failure {
    let (retryable, wait) = match again {
        Again::May => (true, None),
        Again::After(wait) => (true, Some(wait)),
        Again::MayNot => (false, None),
    };
    Failure {
        error: Error {
            error_type: ErrorType(error_type.to_owned()),
            message: "It failed.".to_owned(),
            details,
        },
        retryable,
        retry_after_seconds: wait,
    }
}

/// Returns a violation, as an error's details.
fn violation() -> Map<String, Value> {
    Violation {
        at: Pointer::root().key("type"),
        expected: "a stated error type".to_owned(),
        found: Found::String,
    }
    .details()
}

/// The engine or a runner makes, of an attempt, exactly the six error types of errors §3.1 with which it fails an attempt (machine §2).
///
/// Scenario: each error type of errors §3, as a failure with no details and with a violation, saying that another attempt may follow and that none may, with no wait; each built as one that the engine made.
///
/// Expected behavior:
/// - of exactly `attempt.lost`, `attempt.timed_out`, `attempt.no_worker`, `attempt.no_runner`, `result.violated` and `failure.violated` some such failure is built;
/// - every other type, `closing.missing` among them, is refused as one that a made failure may not name, whatever the failure holds, and so is a kind's own type.
#[test]
fn the_engine_or_a_runner_makes_of_an_attempt_the_six_types_that_fail_it() {
    let built = |error_type: &str| {
        [None, Some(violation())]
            .into_iter()
            .flat_map(|details| {
                [Again::May, Again::MayNot].map(|again| failure(error_type, details.clone(), again))
            })
            .map(Made::new)
            .collect::<Vec<_>>()
    };
    let kept: Vec<String> = (EngineErrorType::ALL.into_iter())
        .map(|engine_type| engine_type.to_string())
        .filter(|error_type| built(error_type).iter().any(Result::is_ok))
        .collect();
    assert_eq!(
        kept,
        [
            "attempt.lost",
            "attempt.timed_out",
            "attempt.no_worker",
            "attempt.no_runner",
            "result.violated",
            "failure.violated"
        ]
    );
    for error_type in (EngineErrorType::ALL.into_iter())
        .map(|engine_type| engine_type.to_string())
        .filter(|error_type| !kept.contains(error_type))
        .chain(["shop.busy".to_owned()])
    {
        assert!(
            built(&error_type)
                .into_iter()
                .all(|built| built == Err(NotMade::NotTheEngines)),
            "{error_type}"
        );
    }
}

/// A failure that the engine made holds the details that its type's row states: none, or a violation and nothing beside it; and its details are judged before what it says of another attempt.
///
/// Scenario: each of the six, written here by hand with what its row states, the four `attempt.` types none and the two `violated` a violation, and with its row's word on another attempt; each with the details that its row does not state; `result.violated` with a member beside the violation's three, and with a `found` that is no kind of value; and `attempt.lost` with a violation, saying that no other attempt may follow.
///
/// Expected behavior:
/// - each of the six with the details that its row states is built;
/// - each other is refused as not holding its details, the last though it says too what its row does not.
#[test]
fn a_made_failure_holds_the_details_that_its_row_states() {
    let six = [
        ("attempt.lost", None, Again::May),
        ("attempt.timed_out", None, Again::May),
        ("attempt.no_worker", None, Again::May),
        ("attempt.no_runner", None, Again::MayNot),
        ("result.violated", Some(violation()), Again::May),
        ("failure.violated", Some(violation()), Again::MayNot),
    ];
    let mut beside = violation();
    beside.insert("note".to_owned(), json!(1));
    let mut no_kind = violation();
    no_kind.insert("found".to_owned(), json!("thing"));
    let mut refused = vec![
        ("result.violated", Some(beside), Again::May),
        ("result.violated", Some(no_kind), Again::May),
        ("attempt.lost", Some(violation()), Again::MayNot),
    ];
    for (error_type, details, again) in six {
        assert!(
            Made::new(failure(error_type, details.clone(), again)).is_ok(),
            "{error_type}"
        );
        let other = match details {
            Some(_) => None,
            None => Some(violation()),
        };
        refused.push((error_type, other, again));
    }
    for (error_type, details, again) in refused {
        assert_eq!(
            Made::new(failure(error_type, details.clone(), again)),
            Err(NotMade::NotItsDetails),
            "{error_type} {details:?}"
        );
    }
}

/// A failure that the engine made gives the violation that it holds where its type's row states one, and none where it states none.
///
/// Scenario: each of the six, built with the details that its row states and its row's word on another attempt, its violation asked for.
///
/// Expected behavior:
/// - `result.violated` and `failure.violated` give the violation that they hold, as it was written;
/// - the four `attempt.` types give none.
#[test]
fn a_made_failure_gives_the_violation_that_its_row_states() {
    let six = [
        ("attempt.lost", None, Again::May),
        ("attempt.timed_out", None, Again::May),
        ("attempt.no_worker", None, Again::May),
        ("attempt.no_runner", None, Again::MayNot),
        ("result.violated", Some(violation()), Again::May),
        ("failure.violated", Some(violation()), Again::MayNot),
    ];
    let given = six.map(|(error_type, details, again)| {
        let made = Made::new(failure(error_type, details, again)).unwrap();
        made.violation().map(|violation| violation.details())
    });
    assert_eq!(
        given,
        [None, None, None, None, Some(violation()), Some(violation())]
    );
}

/// A failure that the engine made says of another attempt what its type's row says: that one may follow, with no wait, where the row allows one; that none may, with no wait, where the row allows none; and what the failure said where the row leaves it to the failure.
///
/// Scenario: `attempt.timed_out`, whose row allows another attempt, saying that one may follow, that none may, and that one may after a minute; `attempt.no_runner`, whose row allows none, saying that none may follow, that one may, that one may after a minute, and that none may with a wait of a minute named; and `failure.violated`, whose row keeps what the failure said, saying that none may follow after a minute.
///
/// Expected behavior:
/// - the first `attempt.timed_out` and the first `attempt.no_runner` are built, and each other of theirs is refused as not saying what its row says;
/// - the `failure.violated` is built as it was given.
#[test]
fn a_made_failure_says_of_another_attempt_what_its_row_says() {
    let minute = Duration::from_mins(1);
    assert!(Made::new(failure("attempt.timed_out", None, Again::May)).is_ok());
    assert!(Made::new(failure("attempt.no_runner", None, Again::MayNot)).is_ok());
    let waiting_for_none = Failure {
        retry_after_seconds: Some(minute),
        ..failure("attempt.no_runner", None, Again::MayNot)
    };
    for not_its_row in [
        failure("attempt.timed_out", None, Again::MayNot),
        failure("attempt.timed_out", None, Again::After(minute)),
        failure("attempt.no_runner", None, Again::May),
        failure("attempt.no_runner", None, Again::After(minute)),
        waiting_for_none,
    ] {
        assert_eq!(
            Made::new(not_its_row.clone()),
            Err(NotMade::NotWhatItsRowSays),
            "{not_its_row:?}"
        );
    }
    let kept = Failure {
        retry_after_seconds: Some(minute),
        ..failure("failure.violated", Some(violation()), Again::MayNot)
    };
    assert_eq!(
        Made::new(kept.clone()).map(|made| made.failure().clone()),
        Ok(kept)
    );
}

/// A failure that the engine made is written as the failure that it holds, and read through the one function that judges it.
///
/// Scenario: a made `attempt.no_worker`, written; what it wrote, read back; and the same failure saying that no other attempt may follow, read.
///
/// Expected behavior:
/// - it is written as its failure, and reads back as itself;
/// - the second is refused.
#[test]
fn a_made_failure_is_read_through_the_one_function_that_judges_it() {
    let made = Made::new(failure("attempt.no_worker", None, Again::May)).unwrap();
    let written = serde_json::to_value(&made).unwrap();
    assert_eq!(
        written,
        json!({"type": "attempt.no_worker", "message": "It failed.", "retryable": true})
    );
    assert_eq!(read::<Made>(&written), Some(made));
    assert_eq!(
        read::<Made>(
            &json!({"type": "attempt.no_worker", "message": "It failed.", "retryable": false})
        ),
        None
    );
}

/// Each failure past a limit is the engine's, of its error type, with its message, no details, and another attempt allowed.
///
/// Scenario: the failures that the engine makes of an attempt that no worker that carries its kind and version was handed, that went 90 seconds with no beat, and that had not ended by its deadline.
///
/// Expected behavior:
/// - they are of `attempt.no_worker`, `attempt.lost` and `attempt.timed_out`;
/// - each has its message, the 90 seconds' written from [`LOST_AFTER`], no details, `retryable` true and no wait;
/// - [`Made::new`] takes each as it stands;
/// - [`LOST_AFTER`] is 90 seconds.
#[test]
fn each_failure_past_a_limit_is_the_engine_s_of_its_error_type() {
    let rows = [
        (
            LimitFailure::NoWorker,
            "attempt.no_worker",
            "No worker that carries the attempt's kind and version was handed it.",
        ),
        (
            LimitFailure::Lost,
            "attempt.lost",
            "No beat came for 90 seconds.",
        ),
        (
            LimitFailure::TimedOut,
            "attempt.timed_out",
            "The attempt had not ended by its deadline.",
        ),
    ];
    for (limit, error_type, message) in rows {
        let error_type = ErrorType(error_type.to_owned());
        assert_eq!(limit.error_type().error_type(), error_type);
        let expected = Failure {
            error: Error {
                error_type,
                message: message.to_owned(),
                details: None,
            },
            retryable: true,
            retry_after_seconds: None,
        };
        let made = limit.made();
        assert_eq!(made.failure(), &expected);
        assert_eq!(Made::new(expected), Ok(made));
    }
    assert_eq!(LOST_AFTER, Duration::from_secs(90));
}

/// The failure with which a runner settles an attempt that nothing of it runs is the engine's, of `attempt.no_runner`, which allows no other attempt (errors §3.1).
///
/// Scenario: the failure that [`Made::no_runner`] gives, and the same failure written here by hand, built by [`Made::new`].
///
/// Expected behavior:
/// - it is of `attempt.no_runner`, with its message, no details, `retryable` false and no wait;
/// - [`Made::new`] takes it as it stands.
#[test]
fn the_failure_of_no_runner_is_the_engine_s() {
    let expected = Failure {
        error: Error {
            error_type: ErrorType("attempt.no_runner".to_owned()),
            message: "The server's runner mounts no program of the kind.".to_owned(),
            details: None,
        },
        retryable: false,
        retry_after_seconds: None,
    };
    assert_eq!(Made::no_runner().failure(), &expected);
    assert_eq!(Made::new(expected), Ok(Made::no_runner()));
}
