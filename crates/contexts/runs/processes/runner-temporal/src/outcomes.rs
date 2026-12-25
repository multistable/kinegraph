// SPDX-License-Identifier: Apache-2.0
//! What the runner takes of Temporal's outcome of an activity (Temporal runner §5), as the runner's own plain values: how the attempt settled, as `attempt_settled` carries it. A result or a failure is what the worker gave, which the machine judges; a limit of Temporal's that ran out is a failure that the engine made.

use std::time::Duration;

use graphs::ErrorType;
use runs::{Error, Failure, LimitFailure, MOST_AGREED, Made, Settled, Settlement};
use serde_json::Value;

use crate::{Payload, Unread, value_of};

/// The most that a delay before a next try may be: 2^53 − 1 seconds, as a failure's `retry_after_seconds` is read (types §2.6).
const MOST_WAIT: Duration = Duration::from_secs(MOST_AGREED);

/// How Temporal says that an activity ended (Temporal runner §5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The activity completed, with its result.
    Completed(Payload),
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
    pub details: Vec<Payload>,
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
    /// [`Unread::DetailsPastOne`] where it has more than one detail; of its one detail, what [`value_of`] refuses, and [`Unread::DetailNotAnObject`] where the detail is no object; and [`Unread::WaitPastTheMost`] where its delay is past 2^53 − 1 seconds.
    pub fn failure(&self) -> Result<Failure, Unread> {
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
        if self.next_retry_delay.is_some_and(|delay| delay > MOST_WAIT) {
            return Err(Unread::WaitPastTheMost);
        }
        Ok(Failure {
            error: Error {
                error_type: ErrorType(self.failure_type.clone()),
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

    /// Returns the failure that the engine makes of an attempt past this limit, as [`LimitFailure::made`] gives it.
    ///
    /// # Panics
    ///
    /// Never: [`Made::new`], the one maker of a [`Made`], takes each of the three failures past a limit, as the tests of the published language of runs hold.
    #[must_use]
    #[expect(
        clippy::expect_used,
        reason = "the one maker of a made failure takes each failure past a limit, as a test holds"
    )]
    pub fn made(self) -> Made {
        let made = self.failure().made();
        made.expect("the engine makes this failure of an attempt past a limit")
    }
}

/// Returns how the attempt whose activity ended with `outcome` settled, as `attempt_settled` carries it (machine §2, Temporal runner §5): a completed activity's result, and an application failure's failure, each as the worker gave it, which the machine judges; and of a limit that ran out, the failure that the engine makes.
///
/// # Errors
///
/// What [`value_of`] refuses of a result, and what [`ApplicationFailure::failure`] refuses of a failure.
pub fn settled(outcome: &Outcome) -> Result<Settled, Unread> {
    Ok(match outcome {
        Outcome::Completed(result) => Settled::Given(Settlement::Result(value_of(result)?)),
        Outcome::Failed(failure) => Settled::Given(Settlement::Failure(failure.failure()?)),
        Outcome::TimedOut(timeout) => Settled::Made(timeout.made()),
    })
}
