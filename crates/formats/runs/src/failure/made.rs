// SPDX-License-Identifier: Apache-2.0
//! A failure that the engine made of an attempt (machine §2): one of the errors of errors §3.1 that no library or provider makes, with what its row says of another attempt.
//!
//! The engine settles an attempt as failed where no beat came for it, where it passed its deadline, and where no worker took it (worker §4), and it fails one whose result or failure did not pass with `result.violated` or `failure.violated` (errors §3.1, §4). Such a failure is taken as it stands, and never judged as a worker's is (errors §4), so none exists that errors §3.1 does not state: a [`Made`] is built only by [`Made::new`], and read only through it.

use std::fmt;

use graphs::{AnotherAttempt, EngineErrorType, FailsAnAttempt};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::{Failure, Violation, attempt_error_details};

/// A failure that the engine made of an attempt: its error type is one of errors §3.1 that settles an attempt of any kind and that no library or provider makes, its details are those that its row states, and it says of another attempt what its row says.
///
/// It is written as the failure that it holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Made(Failure);

/// Why a failure is not one that the engine makes of an attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotMade {
    /// Its error type is not one that the engine alone makes of an attempt: it is a kind's own, one that a library or a provider makes, or one that settles no attempt or none of every kind.
    NotTheEngines,
    /// Its `details` are not those that its type's row states: none, or a violation and nothing beside it.
    NotItsDetails,
    /// It says of another attempt what its type's row does not: where the row allows another, `retryable` is not true or a wait is named; where it does not, `retryable` is not false or a wait is named.
    NotWhatItsRowSays,
}

impl Made {
    /// Returns `failure` as one that the engine made of an attempt, or why it is none (errors §3.1).
    ///
    /// Its error type is one for which [`graphs::ErrorType::fails_an_attempt`] answers of every kind and [`EngineErrorType::in_a_failure`] answers no: those two questions, and no list of their own, say which. Its details are those that [`attempt_error_details`] states for that type: none, or a [`Violation`], written exactly as the type writes one. And it says of another attempt what the type's row says ([`EngineErrorType::another_attempt`]): `retryable` true and no wait where the row allows another, false and no wait where it does not, and whatever the failure said where the row leaves it to the failure.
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
        let made = match error_type.fails_an_attempt() {
            FailsAnAttempt::OfEveryKind => {
                EngineErrorType::of(error_type).filter(|made| !made.in_a_failure())
            }
            FailsAnAttempt::OfAKindThatTakesAConnection
            | FailsAnAttempt::OfAKindThatStatesIt
            | FailsAnAttempt::OfNoKind => None,
        }
        .ok_or(NotMade::NotTheEngines)?;
        if !its_details(made, failure.error.details.as_ref()) {
            return Err(NotMade::NotItsDetails);
        }
        let no_wait = failure.retry_after_seconds.is_none();
        let as_its_row_says = match made.another_attempt() {
            Some(AnotherAttempt::Allowed) => failure.retryable && no_wait,
            Some(AnotherAttempt::NotAllowed) => !failure.retryable && no_wait,
            Some(AnotherAttempt::AsTheFailureSaid) => true,
            None => false,
        };
        if !as_its_row_says {
            return Err(NotMade::NotWhatItsRowSays);
        }
        Ok(Self(failure))
    }

    /// Returns the failure.
    #[must_use]
    pub fn failure(&self) -> &Failure {
        &self.0
    }
}

/// Returns whether `details` are those that errors §3.1 states for `made`: none where it states none, and a violation where it states one, which reads as a [`Violation`] and is written back exactly as it stands. Where it states any other, none pass, since no type here writes them.
fn its_details(made: EngineErrorType, details: Option<&Map<String, Value>>) -> bool {
    match (attempt_error_details(made), details) {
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
            Self::NotTheEngines => "an error type that the engine alone makes of an attempt",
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
