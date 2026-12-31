// SPDX-License-Identifier: Apache-2.0
//! A failure that the engine made of an attempt (machine §2): one of the six errors of errors §3.1 with which the engine or a runner fails an attempt, with what its row says of another attempt, and the violation that it holds where its row states one.
//!
//! The engine settles an attempt as failed where no beat came for it, where it passed its deadline, and where no worker was handed it in its `timeout_seconds` (worker §4); a runner settles as failed, with `attempt.no_runner`, the attempt at the work of a process that is mounted under another (local runner §3); the Temporal runner settles as failed, with `attempt.no_worker`, an attempt that a worker which does not carry its kind and version was handed, and that Temporal's library failed (Temporal runner §5); and the engine fails one whose result or failure did not pass with `result.violated` or `failure.violated` (errors §3.1, §4). Such a failure is taken as it stands, and never judged as a worker's is (errors §4), so none exists that errors §3.1 does not state: a [`Made`] is built by [`Made::new`], and by [`LimitFailure::made`] and [`Made::no_runner`] of the four that [`Made::new`] takes as they stand, and read only through [`Made::new`]; its violation is read by [`Made::violation`] alone.
//!
//! The three that the engine makes of an attempt past one of its limits are [`LimitFailure`]'s, each written once with its message: `attempt.no_worker`, `attempt.lost` and `attempt.timed_out`; and [`LOST_AFTER`] is the 90 seconds with no beat after which an attempt is lost, which the message of `attempt.lost` reads.

use std::fmt;
use std::time::Duration;

use graphs::{AnotherAttempt, EngineErrorType};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::{Error, Failure, Violation, attempt_error_details};

/// How long an attempt that a worker was handed may go with no beat: "An attempt with no beat for 90 seconds, counted from the instant at which it was handed out and then from its latest beat, is *lost*" (worker §4).
pub const LOST_AFTER: Duration = Duration::from_secs(90);

/// One of the three failures that the engine makes of an attempt past one of its limits (worker §4, errors §3.1). The Temporal runner makes [`LimitFailure::NoWorker`] too of an attempt that a worker which does not carry its kind and version was handed, and that Temporal's library failed (Temporal runner §5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimitFailure {
    /// No worker that carries the attempt's kind and version was handed it: `attempt.no_worker`.
    NoWorker,
    /// No beat came for [`LOST_AFTER`]: `attempt.lost`.
    Lost,
    /// The attempt had not ended by its deadline: `attempt.timed_out`.
    TimedOut,
}

impl LimitFailure {
    /// Returns the engine's error type of the failure (errors §3.1): `attempt.no_worker`, `attempt.lost` and `attempt.timed_out`.
    #[must_use]
    pub const fn error_type(self) -> EngineErrorType {
        match self {
            Self::NoWorker => EngineErrorType::AttemptNoWorker,
            Self::Lost => EngineErrorType::AttemptLost,
            Self::TimedOut => EngineErrorType::AttemptTimedOut,
        }
    }

    /// Returns the failure that the engine makes (errors §3.1): its [`LimitFailure::error_type`], a message with no value in it, no details, and another attempt allowed, as the type's row says.
    ///
    /// It is made here, beside [`Made`], and not through [`Made::new`], which takes each of the three as it stands: held by `each_failure_past_a_limit_is_the_engine_s_of_its_error_type`.
    #[must_use]
    pub fn made(self) -> Made {
        let message = match self {
            Self::NoWorker => {
                "No worker that carries the attempt's kind and version was handed it.".to_owned()
            }
            Self::Lost => format!("No beat came for {} seconds.", LOST_AFTER.as_secs()),
            Self::TimedOut => "The attempt had not ended by its deadline.".to_owned(),
        };
        Made(Failure {
            error: Error {
                error_type: self.error_type().error_type(),
                message,
                details: None,
            },
            retryable: true,
            retry_after_seconds: None,
        })
    }
}

/// A failure that the engine made of an attempt: its error type is one that such a failure may name ([`EngineErrorType::in_a_made_failure`]), its details are those that its row states, and it says of another attempt what its row says.
///
/// It is written as the failure that it holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Made(Failure);

/// Why a failure is not one that the engine makes of an attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotMade {
    /// Its error type is not one that a made failure may name: it is a kind's own, one that a library or a provider makes, or one of the engine's that is no attempt's failure.
    NotTheEngines,
    /// Its `details` are not those that its type's row states: none, or a violation and nothing beside it.
    NotItsDetails,
    /// It says of another attempt what its type's row does not: where the row allows another, `retryable` is not true or a wait is named; where it does not, `retryable` is not false or a wait is named.
    NotWhatItsRowSays,
}

impl Made {
    /// Returns `failure` as one that the engine made of an attempt, or why it is none (errors §3.1).
    ///
    /// Its error type is one for which [`EngineErrorType::in_a_made_failure`] answers yes: that question, and no list of its own, says which. Its details are those that [`attempt_error_details`] states for that type: none, or a [`Violation`], written exactly as the type writes one. And it says of another attempt what the type's row says ([`EngineErrorType::another_attempt`]): `retryable` true and no wait where the row allows another, false and no wait where it does not, and whatever the failure said where the row leaves it to the failure.
    ///
    /// # Errors
    ///
    /// [`NotMade`], with the first of the three that `failure` does not meet, in that order.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphs::ErrorType;
    /// use kinegraph_runs::{Error, Failure, Made, NotMade};
    ///
    /// let failure = |error_type: &str, retryable: bool| Failure {
    ///     error: Error {
    ///         error_type: ErrorType(error_type.to_owned()),
    ///         message: "No beat came.".to_owned(),
    ///         details: None,
    ///     },
    ///     retryable,
    ///     retry_after_seconds: None,
    /// };
    /// assert!(Made::new(failure("attempt.lost", true)).is_ok());
    /// assert_eq!(Made::new(failure("attempt.lost", false)), Err(NotMade::NotWhatItsRowSays));
    /// assert_eq!(Made::new(failure("attempt.crashed", true)), Err(NotMade::NotTheEngines));
    /// assert_eq!(Made::new(failure("shop.busy", true)), Err(NotMade::NotTheEngines));
    /// ```
    pub fn new(failure: Failure) -> Result<Self, NotMade> {
        let error_type = &failure.error.error_type;
        let engine_type = EngineErrorType::of(error_type)
            .filter(|engine_type| engine_type.in_a_made_failure())
            .ok_or(NotMade::NotTheEngines)?;
        if !its_details(engine_type, failure.error.details.as_ref()) {
            return Err(NotMade::NotItsDetails);
        }
        let as_its_row_says = match engine_type.another_attempt().map(AnotherAttempt::retryable) {
            Some(Some(retryable)) => {
                failure.retryable == retryable && failure.retry_after_seconds.is_none()
            }
            Some(None) => true,
            None => false,
        };
        if !as_its_row_says {
            return Err(NotMade::NotWhatItsRowSays);
        }
        Ok(Self(failure))
    }

    /// Returns the failure with which a runner settles the attempt at the work of a process that is mounted under another (local runner §3, errors §3.1): `attempt.no_runner`, with a message with no value in it, no details, and no other attempt, as the type's row says.
    ///
    /// It is made here and not through [`Made::new`], which takes it as it stands: held by `the_failure_of_no_runner_is_the_engine_s`.
    #[must_use]
    pub fn no_runner() -> Self {
        Self(Failure {
            error: Error {
                error_type: EngineErrorType::AttemptNoRunner.error_type(),
                message: "The server's runner mounts no program of the kind.".to_owned(),
                details: None,
            },
            retryable: false,
            retry_after_seconds: None,
        })
    }

    /// Returns the failure.
    #[must_use]
    pub fn failure(&self) -> &Failure {
        &self.0
    }

    /// Returns the violation that it holds as its details: one for `result.violated` and `failure.violated`, whose details are a violation and nothing beside it, as [`Made::new`] holds them; none for a type that states none (errors §3.1).
    #[must_use]
    pub fn violation(&self) -> Option<Violation> {
        let details = self.0.error.details.clone()?;
        serde_json::from_value(Value::Object(details)).ok()
    }
}

/// Returns whether `details` are those that errors §3.1 states for `engine_type`: none where it states none, and a violation where it states one, which reads as a [`Violation`] and is written back exactly as it stands. Where it states any other, none pass, since no type here writes them.
fn its_details(engine_type: EngineErrorType, details: Option<&Map<String, Value>>) -> bool {
    match (attempt_error_details(engine_type), details) {
        (None, None) => true,
        (Some(stated), Some(details)) => {
            stated == Violation::schema()
                && serde_json::from_value::<Violation>(Value::Object(details.clone()))
                    .is_ok_and(|violation| violation.details() == *details)
        }
        (None, Some(_)) | (Some(_), None) => false,
    }
}

impl fmt::Display for NotMade {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NotTheEngines => "an error type that a failure that the engine made may name",
            Self::NotItsDetails => "the details that its error type's row states",
            Self::NotWhatItsRowSays => "what its error type's row says of another attempt",
        })
    }
}

impl Serialize for Made {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Made {
    /// Reads a failure, and then holds it to what [`Made::new`] holds it to.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let failure = Failure::deserialize(deserializer)?;
        Self::new(failure).map_err(|not| D::Error::custom(format!("expected {not}")))
    }
}
