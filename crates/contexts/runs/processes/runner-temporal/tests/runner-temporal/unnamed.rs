// SPDX-License-Identifier: Apache-2.0
//! A job of a type that its worker does not name (Temporal runner §5): Temporal's library fails it at once, as an application failure of the type `NotFoundError`, and the runner settles its attempt as `attempt.no_worker`, read by the type alone; a failure of any other type is read as the worker gave it.

use std::time::Duration;

use graphs::ErrorType;
use kinegraph_runner_temporal::{ApplicationFailure, Outcome, Unread, read, taken};
use runs::{LimitFailure, MOST_AGREED, Settled, Settlement};

use crate::plain;

/// Returns an application failure of the type `failure_type`, with the message that Temporal's library writes of an activity that its worker does not name, no detail, and no mark.
fn of_type(failure_type: &str) -> ApplicationFailure {
    ApplicationFailure {
        failure_type: failure_type.to_owned(),
        message: "Activity function shop.refund@1 is not registered on this worker".to_owned(),
        details: Vec::new(),
        non_retryable: false,
        next_retry_delay: None,
    }
}

/// An application failure of the type `NotFoundError` settles its attempt as `attempt.no_worker`, which the engine makes, whatever its message, its details and its mark.
///
/// Scenario: how an attempt settled is read, and taken, of application failures of the type `NotFoundError`: as Temporal's library writes one; with an empty message; with one detail that is an object; with one that is not JSON; with two details; marked as not to be tried again; and with a delay a nanosecond past 2^53 − 1 seconds.
///
/// Expected behavior:
/// - each reads as the failure that the engine makes where no worker that carries the attempt's kind and version was handed it, as `LimitFailure::NoWorker` makes it;
/// - each is taken as the same.
#[test]
fn not_found_error_is_no_worker() {
    let past = Duration::from_secs(MOST_AGREED) + Duration::from_nanos(1);
    let not_found = of_type("NotFoundError");
    let rows = [
        not_found.clone(),
        ApplicationFailure {
            message: String::new(),
            ..not_found.clone()
        },
        ApplicationFailure {
            details: vec![plain(r#"{"order":"o-1"}"#)],
            ..not_found.clone()
        },
        ApplicationFailure {
            details: vec![plain("{")],
            ..not_found.clone()
        },
        ApplicationFailure {
            details: vec![plain("{}"), plain("{}")],
            ..not_found.clone()
        },
        ApplicationFailure {
            non_retryable: true,
            ..not_found.clone()
        },
        ApplicationFailure {
            next_retry_delay: Some(past),
            ..not_found
        },
    ];
    let no_worker = Settled::Made(LimitFailure::NoWorker.made());
    for failure in rows {
        let outcome = Outcome::Failed(failure.clone());
        assert_eq!(read(&outcome), Ok(no_worker.clone()), "{failure:?}");
        assert_eq!(taken(&outcome), no_worker, "{failure:?}");
    }
}

/// A failure whose type is not exactly `NotFoundError` is not `attempt.no_worker`: one that differs from it by case is no error type, and one that is an error type of the form is the worker's failure.
///
/// Scenario: how an attempt settled is read of application failures of the types `notfounderror`, `NOTFOUNDERROR`, `notFoundError` and `NotFoundError.` and of the error type `shop.not_found_error`, each with no detail and no mark.
///
/// Expected behavior:
/// - each of the first four is unread, as a type that is not written as an error type is;
/// - the last is the failure that the worker gave, of its own type, given and not made.
#[test]
fn no_other_type_is_no_worker() {
    for failure_type in [
        "notfounderror",
        "NOTFOUNDERROR",
        "notFoundError",
        "NotFoundError.",
    ] {
        let outcome = Outcome::Failed(of_type(failure_type));
        assert_eq!(
            read(&outcome),
            Err(Unread::NotAnErrorType),
            "{failure_type}"
        );
    }
    let stated = of_type("shop.not_found_error");
    let Ok(Settled::Given(Settlement::Failure(given))) = read(&Outcome::Failed(stated.clone()))
    else {
        panic!("not given: {stated:?}");
    };
    assert_eq!(
        given.error.error_type,
        ErrorType("shop.not_found_error".to_owned())
    );
    assert_eq!(given.error.message, stated.message);
}
