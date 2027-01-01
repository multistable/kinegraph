// SPDX-License-Identifier: Apache-2.0
//! What the runner takes of Temporal's outcome of an activity (Temporal runner §5, §10, worker §3), as the runner's own plain values: how the attempt settled, as `attempt_settled` carries it. A result or a failure is what the worker gave, which the machine judges; the failure with which Temporal's library fails a job of a type that its worker does not name is `attempt.no_worker`, which the engine makes; a limit of Temporal's that ran out is a failure that the engine made; and an outcome that the runner cannot read is the failure that the engine makes of its attempt, a result as `result.violated` and a failure as `failure.violated`, each with the violation that says what was not read ([`taken`]).

use std::time::Duration;

use graphs::{EngineErrorType, ErrorType};
use nesting::Twice;
use pointer::Step;
use runs::{
    Error, Failure, Found, LimitFailure, MOST_RETRY_AFTER, Made, Pointer, Settled, Settlement,
    Violation,
};
use serde_json::Value;

use crate::{Encoded, Unread, one_value, value_of};

/// How Temporal says that an activity ended (Temporal runner §5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The activity completed, with its result: the values that Temporal handed, of which one is read ([`one_value`]).
    Completed(Vec<Encoded>),
    /// The activity failed, with an application failure of Temporal's.
    Failed(ApplicationFailure),
    /// A limit of Temporal's on the activity ran out.
    TimedOut(Timeout),
}

/// An application failure of Temporal's, as a worker gives a failure (Temporal runner §5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApplicationFailure {
    /// Its type: the error's `type`.
    pub failure_type: String,
    /// Its message: the error's `message`.
    pub message: String,
    /// Its details: none, or one, the error's `details`.
    pub details: Vec<Encoded>,
    /// Whether it is marked as not to be tried again: where `retryable` is false.
    pub non_retryable: bool,
    /// Its delay before a next try: the failure's `retry_after_seconds`, where it names one.
    pub next_retry_delay: Option<Duration>,
}

impl ApplicationFailure {
    /// Returns the failure that the worker gave: its error's type, message and details, `retryable` where it is not marked as not to be tried again, and its delay as `retry_after_seconds`.
    ///
    /// # Errors
    ///
    /// [`Unread::NotAnErrorType`] where its type is not written as an error type is; [`Unread::DetailsPastOne`] where it has more than one detail; of its one detail, what [`value_of`] refuses, and [`Unread::DetailNotAnObject`] where the detail is no object; and [`Unread::WaitPastTheMost`] where its delay is past [`MOST_RETRY_AFTER`].
    pub fn failure(&self) -> Result<Failure, Unread> {
        let error_type = ErrorType::written(&self.failure_type).ok_or(Unread::NotAnErrorType)?;
        let details = match self.details.as_slice() {
            [] => None,
            [detail] => match value_of(detail)? {
                Value::Object(details) => Some(details),
                Value::Null
                | Value::Bool(_)
                | Value::Number(_)
                | Value::String(_)
                | Value::Array(_) => return Err(Unread::DetailNotAnObject),
            },
            [_, _, ..] => return Err(Unread::DetailsPastOne),
        };
        if self
            .next_retry_delay
            .is_some_and(|delay| delay > MOST_RETRY_AFTER)
        {
            return Err(Unread::WaitPastTheMost);
        }
        Ok(Failure {
            error: Error {
                error_type,
                message: self.message.clone(),
                details,
            },
            retryable: !self.non_retryable,
            retry_after_seconds: self.next_retry_delay,
        })
    }
}

/// A limit of Temporal's on an activity, each the attempt's `timeout_seconds` but the heartbeat's (worker §4, Temporal runner §5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timeout {
    /// No worker started the activity in its `timeout_seconds`: `SCHEDULE_TO_START`.
    ScheduleToStart,
    /// The activity ran for its `timeout_seconds`: `START_TO_CLOSE`.
    StartToClose,
    /// No heartbeat came for [`runs::LOST_AFTER`]: `HEARTBEAT`.
    Heartbeat,
}

impl Timeout {
    /// Returns the failure that the engine makes of an attempt past this limit (worker §4, errors §3.1): `attempt.no_worker` past `SCHEDULE_TO_START`, `attempt.timed_out` past `START_TO_CLOSE`, and `attempt.lost` past `HEARTBEAT`.
    #[must_use]
    pub const fn failure(self) -> LimitFailure {
        match self {
            Self::ScheduleToStart => LimitFailure::NoWorker,
            Self::StartToClose => LimitFailure::TimedOut,
            Self::Heartbeat => LimitFailure::Lost,
        }
    }
}

/// The type of the application failure with which Temporal's library fails at once an activity whose type its worker does not name, in Rust and in Python alike. It is no error type (errors §2): the runner reads a failure of that type by its type alone, and settles the attempt as `attempt.no_worker` (Temporal runner §5).
const NOT_NAMED: &str = "NotFoundError";

/// Returns what is read of Temporal's outcome of an activity, `outcome`, as how its attempt settled, as `attempt_settled` carries it (machine §2, Temporal runner §5): a completed activity's result, and an application failure's failure, each as the worker gave it, which the machine judges; of an application failure whose type is exactly the one with which Temporal's library fails a job of a type that its worker does not name, whatever its message, its details and its mark, the failure that the engine makes where no worker that carries the kind and version was handed the attempt, `attempt.no_worker`; and of a limit that ran out, the failure that the engine makes.
///
/// # Errors
///
/// What [`one_value`] refuses of a result, and what [`ApplicationFailure::failure`] refuses of a failure.
pub fn read(outcome: &Outcome) -> Result<Settled, Unread> {
    Ok(match outcome {
        Outcome::Completed(result) => Settled::Given(Settlement::Result(one_value(result)?)),
        Outcome::Failed(failure) if failure.failure_type == NOT_NAMED => {
            Settled::Made(LimitFailure::NoWorker.made())
        }
        Outcome::Failed(failure) => Settled::Given(Settlement::Failure(failure.failure()?)),
        Outcome::TimedOut(timeout) => Settled::Made(timeout.failure().made()),
    })
}

/// Returns how the attempt whose activity ended with `outcome` settled: as [`read()`] reads it, and where it cannot read the outcome, as the failure that the engine makes of the attempt, `result.violated` of a result and `failure.violated` of a failure, whose message and violation say what was not read. A `failure.violated` says of another attempt what the failure said, and keeps its delay where the delay is within the most.
#[must_use]
pub fn taken(outcome: &Outcome) -> Settled {
    let unread = match read(outcome) {
        Ok(taken) => return taken,
        Err(unread) => unread,
    };
    match outcome {
        Outcome::Completed(values) => made(result_violated(values, unread)),
        Outcome::Failed(failure) => failure_violated(failure, unread),
        Outcome::TimedOut(timeout) => Settled::Made(timeout.failure().made()),
    }
}

/// What a failure that cannot be read said of another attempt, as far as that much of it can be read.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OfAnother {
    /// Whether another attempt could help.
    pub(crate) retryable: bool,
    /// The wait before one, where the failure said one, within the most or past it.
    pub(crate) wait: Option<Duration>,
}

/// Returns how an attempt settles whose failure cannot be read: as the engine's `failure.violated` (errors §3.1), whose message is `message`, and whose details are `violation`, with `at` counted from the failure, or from the signal by which the work of a mounted process ended. It says of another attempt what the failure `said`, and keeps its wait before one where that is within the most.
pub(crate) fn failure_unread(message: &str, violation: &Violation, said: OfAnother) -> Settled {
    made(Failure {
        error: Error {
            error_type: EngineErrorType::FailureViolated.error_type(),
            message: message.to_owned(),
            details: Some(violation.details()),
        },
        retryable: said.retryable,
        retry_after_seconds: said.wait.filter(|wait| *wait <= MOST_RETRY_AFTER),
    })
}

/// Returns how an attempt settles with `failure`, which the engine makes of it: a `result.violated` or a `failure.violated`, whose details are a violation.
///
/// # Panics
///
/// Never: [`Made::new`] takes a violation as the details of either type, with what each type's row says of another attempt, as `an_outcome_that_cannot_be_read_fails_its_attempt_as_violated` holds of every case of an activity's, and `a_word_that_the_work_ended_settles_its_attempt_whatever_its_form` of a mounted process's.
#[expect(
    clippy::expect_used,
    reason = "`Made::new` takes each failure that this is given, as two tests hold of every case"
)]
fn made(failure: Failure) -> Settled {
    Settled::Made(Made::new(failure).expect("the engine makes this failure of an attempt"))
}

/// Returns the engine's failure of an attempt whose result, as Temporal handed it in `values`, is unread, `unread`: `result.violated`, at a key that an object of the result names twice, found as the kind of the value at its second naming; and else of the whole result, found as an object or an array where it nests too deep, and else not found as a value.
fn result_violated(values: &[Encoded], unread: Unread) -> Failure {
    let (at, found) = match (unread, values) {
        (Unread::KeyNamedTwice, [value]) => named_twice(&[], &value.data),
        (Unread::TooDeep, [value]) => (Pointer::root(), nested(&value.data)),
        _ => (Pointer::root(), Found::Missing),
    };
    let violation = Violation {
        at,
        expected: expected(unread),
        found,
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

/// Returns how an attempt settles whose failure, `failure`, is unread, `unread`: as the engine's `failure.violated`, with `at` counted from the failure as it is written (errors §3.1): at its type, at its details, at a key that its detail names twice in one object, or at its delay, which says of another attempt what the failure said, and keeps the delay where it is within the most.
fn failure_violated(failure: &ApplicationFailure, unread: Unread) -> Settled {
    let details = Pointer::of(&steps_to_details());
    let (at, found) = match unread {
        Unread::WaitPastTheMost => (Pointer::root().key("retry_after_seconds"), Found::Number),
        Unread::NotAnErrorType => (Pointer::root().key("type"), Found::String),
        Unread::DetailsPastOne => (details, Found::Array),
        Unread::DetailNotAnObject => {
            let detail = failure.details.first().map(value_of);
            let found = detail
                .and_then(Result::ok)
                .map_or(Found::Missing, |value| Found::of(&value));
            (details, found)
        }
        Unread::TooDeep => {
            let detail = failure.details.first();
            (
                details,
                detail.map_or(Found::Missing, |detail| nested(&detail.data)),
            )
        }
        Unread::KeyNamedTwice => match failure.details.first() {
            Some(detail) => named_twice(&steps_to_details(), &detail.data),
            None => (details, Found::Missing),
        },
        Unread::NotPlainJson | Unread::NotJson | Unread::NotOneValue => (details, Found::Missing),
    };
    let violation = Violation {
        at,
        expected: expected(unread),
        found,
    };
    let said = OfAnother {
        retryable: !failure.non_retryable,
        wait: failure.next_retry_delay,
    };
    let message = format!("The attempt's failure cannot be read: {}.", says(unread));
    failure_unread(&message, &violation, said)
}

/// Returns the steps from a failure, as it is written (errors §1), to its details: the one detail of an application failure.
fn steps_to_details() -> [Step; 1] {
    [Step::Key("details".to_owned())]
}

/// Returns where the first key that an object of `data`, one JSON text, names twice stands, past the steps `before` to the value that `data` holds, and the kind of the value at its second naming, as `nesting::twice` finds them. Where it finds none, which it never does of data that [`value_of`] refused as naming a key twice, it is the place that `before` leads to, found as missing.
fn named_twice(before: &[Step], data: &[u8]) -> (Pointer, Found) {
    match nesting::twice(data) {
        Some(Twice { at, found }) => (Pointer::of(&[before, &at].concat()), found),
        None => (Pointer::of(before), Found::Missing),
    }
}

/// Returns the kind of value that `data`, one JSON text that nests deeper than a value read may, is found as, as `nesting::opens` reads it, as a request's body that nests too deep is read: an object or an array. Bytes that open as neither give `missing`, which such a text never meets: a value nests only within an object or an array, so a text that nests too deep opens with one of the two.
fn nested(data: &[u8]) -> Found {
    nesting::opens(data).unwrap_or(Found::Missing)
}

/// Returns what was expected where `unread` was met, as a violation's `expected` says it.
fn expected(unread: Unread) -> String {
    match unread {
        Unread::NotOneValue => "one value".to_owned(),
        Unread::NotPlainJson => "a value encoded as json/plain".to_owned(),
        Unread::NotJson => "one JSON text".to_owned(),
        Unread::TooDeep => "a value that nests no deeper than a value read may".to_owned(),
        Unread::KeyNamedTwice => "a key that its object names once".to_owned(),
        Unread::NotAnErrorType => "an error type".to_owned(),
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
        Unread::KeyNamedTwice => "an object in a value names a key twice",
        Unread::NotAnErrorType => "its type is not written as an error type",
        Unread::DetailNotAnObject => "its one detail is not an object",
        Unread::DetailsPastOne => "it has more than one detail",
        Unread::WaitPastTheMost => "its wait before a next attempt is past the most",
    }
}
