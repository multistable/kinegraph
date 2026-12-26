// SPDX-License-Identifier: Apache-2.0
//! An activity's outcome that the runner cannot read, as the failure that the engine makes of its attempt (Temporal runner §5, §10, worker §3): a result as `result.violated`, and a failure as `failure.violated`, each with the violation that says what was not read.

use graphs::EngineErrorType;
use runs::{Error, Failure, Found, MOST_RETRY_AFTER, Made, Pointer, Settled, Violation};

use crate::{ApplicationFailure, Outcome, Unread, settled, value_of};

/// Returns how the attempt whose activity ended with `outcome` settled: as [`settled()`] takes it, and where it cannot read the outcome, as the failure that the engine makes of the attempt, `result.violated` of a result and `failure.violated` of a failure, whose message and violation say what was not read. A `failure.violated` says of another attempt what the failure said, and keeps its delay where the delay is within the most.
///
/// # Panics
///
/// Never: [`Made::new`], the one maker of a [`Made`], takes each failure that this makes, a violation as the details of either type, with what each type's row says of another attempt, as `an_outcome_that_cannot_be_read_fails_its_attempt_as_violated` holds of every case.
#[must_use]
#[expect(
    clippy::expect_used,
    reason = "the one maker of a made failure takes each that this makes, as a test holds of every case"
)]
pub fn taken(outcome: &Outcome) -> Settled {
    let unread = match settled(outcome) {
        Ok(taken) => return taken,
        Err(unread) => unread,
    };
    let failure = match outcome {
        Outcome::Completed(_) => result_violated(unread),
        Outcome::Failed(failure) => failure_violated(failure, unread),
        Outcome::TimedOut(timeout) => return Settled::Made(timeout.made()),
    };
    Settled::Made(Made::new(failure).expect("the engine makes this failure of an attempt"))
}

/// Returns the engine's failure of an attempt whose result is unread, `unread`: `result.violated`, of the whole result, which was not found as a value.
fn result_violated(unread: Unread) -> Failure {
    let violation = Violation {
        at: Pointer::root(),
        expected: expected(unread),
        found: Found::Missing,
    };
    Failure {
        error: Error {
            error_type: EngineErrorType::ResultViolated.error_type(),
            message: format!("The attempt's result cannot be read: {}.", says(unread)),
            details: Some(violation.details()),
        },
        retryable: true,
        retry_after_seconds: None,
    }
}

/// Returns the engine's failure of an attempt whose failure, `failure`, is unread, `unread`: `failure.violated`, at the failure's details or at its delay, which says of another attempt what the failure said, and keeps the delay where it is within the most.
fn failure_violated(failure: &ApplicationFailure, unread: Unread) -> Failure {
    let details = Pointer::root().key("error").key("details");
    let (at, found) = match unread {
        Unread::WaitPastTheMost => (Pointer::root().key("retry_after_seconds"), Found::Number),
        Unread::DetailsPastOne => (details, Found::Array),
        Unread::DetailNotAnObject => {
            let detail = failure.details.first().map(value_of);
            let found = detail
                .and_then(Result::ok)
                .map_or(Found::Missing, |value| Found::of(&value));
            (details, found)
        }
        Unread::NotPlainJson | Unread::NotJson | Unread::TooDeep | Unread::NotOneValue => {
            (details, Found::Missing)
        }
    };
    let violation = Violation {
        at,
        expected: expected(unread),
        found,
    };
    let delay = failure
        .next_retry_delay
        .filter(|delay| *delay <= MOST_RETRY_AFTER);
    Failure {
        error: Error {
            error_type: EngineErrorType::FailureViolated.error_type(),
            message: format!("The attempt's failure cannot be read: {}.", says(unread)),
            details: Some(violation.details()),
        },
        retryable: !failure.non_retryable,
        retry_after_seconds: delay,
    }
}

/// Returns what was expected where `unread` was met, as a violation's `expected` says it.
fn expected(unread: Unread) -> String {
    match unread {
        Unread::NotOneValue => "one value".to_owned(),
        Unread::NotPlainJson => "a value encoded as json/plain".to_owned(),
        Unread::NotJson => "one JSON text".to_owned(),
        Unread::TooDeep => "a value that nests no deeper than a value read may".to_owned(),
        Unread::DetailNotAnObject => "an object".to_owned(),
        Unread::DetailsPastOne => "one detail, or none".to_owned(),
        Unread::WaitPastTheMost => {
            format!("a wait of at most {} seconds", MOST_RETRY_AFTER.as_secs())
        }
    }
}

/// Returns what was not read, as an error's message says it.
const fn says(unread: Unread) -> &'static str {
    match unread {
        Unread::NotOneValue => "Temporal handed no value, or more than one",
        Unread::NotPlainJson => "a value is not encoded as json/plain",
        Unread::NotJson => "a value is not one JSON text",
        Unread::TooDeep => "a value nests deeper than a value read may",
        Unread::DetailNotAnObject => "its one detail is not an object",
        Unread::DetailsPastOne => "it has more than one detail",
        Unread::WaitPastTheMost => "its wait before a next attempt is past the most",
    }
}
