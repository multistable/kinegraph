// SPDX-License-Identifier: Apache-2.0
//! A failure that the engine made of an attempt (machine §2, errors §3.1): which error types it may hold, with which details, and what it says of another attempt; and that it is read through the one function that builds it.

use std::time::Duration;

use graphs::{EngineErrorType, ErrorType};
use kinegraph_runs::{Error, Failure, Found, Made, NotMade, Pointer, Violation};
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

/// The engine makes, of an attempt, exactly the five error types of errors §3.1 that settle an attempt of any kind and that no library or provider makes.
///
/// Scenario: each error type of errors §3, as a failure with no details and with a violation, saying that another attempt may follow and that none may, with no wait; each built as one that the engine made.
///
/// Expected behavior:
/// - of exactly `attempt.lost`, `attempt.timed_out`, `attempt.no_worker`, `result.violated` and `failure.violated` some such failure is built;
/// - every other type is refused as one that the engine does not make, whatever the failure holds, and so is a kind's own type.
#[test]
fn the_engine_makes_of_an_attempt_the_five_types_that_no_library_or_provider_makes() {
    let built = |error_type: &str| {
        [None, Some(violation())]
            .into_iter()
            .flat_map(|details| {
                [Again::May, Again::MayNot].map(|again| failure(error_type, details.clone(), again))
            })
            .map(Made::new)
            .collect::<Vec<_>>()
    };
    let made: Vec<String> = (EngineErrorType::ALL.into_iter())
        .map(|made| made.to_string())
        .filter(|error_type| built(error_type).iter().any(Result::is_ok))
        .collect();
    assert_eq!(
        made,
        [
            "attempt.lost",
            "attempt.timed_out",
            "attempt.no_worker",
            "result.violated",
            "failure.violated"
        ]
    );
    for error_type in (EngineErrorType::ALL.into_iter())
        .map(|made| made.to_string())
        .filter(|error_type| !made.contains(error_type))
        .chain(["shop.busy".to_owned()])
    {
        assert!(
            built(&error_type)
                .into_iter()
                .all(|made| made == Err(NotMade::NotTheEngines)),
            "{error_type}"
        );
    }
}

/// A failure that the engine made holds the details that its type's row states: none, or a violation and nothing beside it.
///
/// Scenario: `attempt.lost`, whose row states no details, with none and with a violation; `result.violated`, whose row states a violation, with one, with none, with a member beside the violation's three, and with a `found` that is no kind of value.
///
/// Expected behavior:
/// - `attempt.lost` with none, and `result.violated` with the violation, are built;
/// - each other is refused as not holding its details.
#[test]
fn a_made_failure_holds_the_details_that_its_row_states() {
    let mut beside = violation();
    beside.insert("note".to_owned(), json!(1));
    let mut no_kind = violation();
    no_kind.insert("found".to_owned(), json!("thing"));
    assert!(Made::new(failure("attempt.lost", None, Again::May)).is_ok());
    assert!(Made::new(failure("result.violated", Some(violation()), Again::May)).is_ok());
    for (error_type, details) in [
        ("attempt.lost", Some(violation())),
        ("result.violated", None),
        ("result.violated", Some(beside)),
        ("result.violated", Some(no_kind)),
    ] {
        assert_eq!(
            Made::new(failure(error_type, details.clone(), Again::May)),
            Err(NotMade::NotItsDetails),
            "{error_type} {details:?}"
        );
    }
}

/// A failure that the engine made says of another attempt what its type's row says: that one may follow, with no wait, where the row allows one; and what the failure said where the row leaves it to the failure.
///
/// Scenario: `attempt.timed_out`, whose row allows another attempt, saying that one may follow, that none may, and that one may after a minute; and `failure.violated`, whose row keeps what the failure said, saying that none may follow after a minute.
///
/// Expected behavior:
/// - the first `attempt.timed_out` is built, and the other two are refused as not saying what their row says;
/// - the `failure.violated` is built as it was given.
#[test]
fn a_made_failure_says_of_another_attempt_what_its_row_says() {
    let minute = Duration::from_mins(1);
    assert!(Made::new(failure("attempt.timed_out", None, Again::May)).is_ok());
    for again in [Again::MayNot, Again::After(minute)] {
        assert_eq!(
            Made::new(failure("attempt.timed_out", None, again)),
            Err(NotMade::NotWhatItsRowSays),
            "{again:?}"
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

/// A failure that the engine made is written as the failure that it holds, and read only through what builds it.
///
/// Scenario: a made `attempt.no_worker`, written; what it wrote, read back; and the same failure saying that no other attempt may follow, read.
///
/// Expected behavior:
/// - it is written as its failure, and reads back as itself;
/// - the second is refused.
#[test]
fn a_made_failure_is_read_only_through_what_builds_it() {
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
