// SPDX-License-Identifier: Apache-2.0
//! The failures of a kind's own code: what a kind states of each (errors §4), and the failure that its handler gives back.
//!
//! A kind states a failure as a [`StatedFailure`], a constant of its error type, its description and the type of its details, and lists it with [`Effect::failure`](crate::Effect::failure). Its handler gives back a [`Failed`], which a stated failure makes. The library does not compare a handler's failure with the kind's list; the engine does (errors §4). A failure passes where the kind states its error type, with the details stated for it, or where its error type is one of the four that a library makes, `attempt.crashed`, `secret.not_found`, `connection.not_found` and `given.violated`, stated by the kind or not, with the details of its row (errors §3.1). Any other fails the attempt with `failure.violated`. The failure of an error type that the library makes is built here too, once, as an attempt and the read of a secret give it.

use std::fmt;
use std::marker::PhantomData;
use std::time::Duration;

use graphs::{AnotherAttempt, EngineErrorType};
use runs::{Error, Failure};
use serde::Serialize;
use serde_json::{Map, Value};

/// The longest wait that a failure states: 2^53 − 1 seconds, [`runs::MOST_AGREED`], the most of
/// a published number not held in 32 bits (types §2.6).
const LONGEST_WAIT: Duration = Duration::from_secs(runs::MOST_AGREED);

/// The details of an error that holds none, which no value is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoDetails {}

/// The type of an error's details, of which a manifest states the schema: a type that serde writes and schemars describes, or [`NoDetails`]. It is sealed: the library alone says what schema a type of details has, which is the schema of what [`StatedFailure::failed_with`] writes.
pub trait Details: sealed::Sealed {}

impl<T: sealed::Sealed> Details for T {}

/// The seal of [`Details`], which a type outside the library cannot take.
mod sealed {
    use schemars::JsonSchema;
    use schemars::generate::Contract;
    use serde::Serialize;
    use serde_json::{Map, Value};

    use super::NoDetails;
    use crate::NotAnEffect;
    use crate::manifested::schema_of;

    /// How a type of details states its schema.
    pub trait Sealed {
        /// Returns the schema of the error's details, as they are written, or none where the error holds none, or why no manifest can state it.
        fn schema() -> Option<Result<Map<String, Value>, NotAnEffect>>;
    }

    impl Sealed for NoDetails {
        fn schema() -> Option<Result<Map<String, Value>, NotAnEffect>> {
            None
        }
    }

    impl<T: Serialize + JsonSchema> Sealed for T {
        fn schema() -> Option<Result<Map<String, Value>, NotAnEffect>> {
            Some(schema_of::<T>(Contract::Serialize))
        }
    }
}

pub(crate) use sealed::Sealed;

/// A failure of a kind's own code, as the kind states it: its error type, which opens with the kind's namespace (errors §2), what went wrong where the kind fails so, and the type of the error's details.
///
/// ```
/// use kinegraph_sdk::StatedFailure;
///
/// /// The payment desk is closed, and opens again.
/// const BUSY: StatedFailure = StatedFailure::new("shop.busy", "The payment desk is closed, and opens again.");
/// ```
pub struct StatedFailure<D = NoDetails> {
    /// The error type, such as `shop.busy`.
    error_type: &'static str,
    /// What went wrong where the kind fails so, for whoever reads the error.
    description: &'static str,
    /// The type of the error's details.
    details: PhantomData<fn() -> D>,
}

impl<D> StatedFailure<D> {
    /// Returns the failure of the error type and the description given, whose details are a `D`.
    #[must_use]
    pub const fn new(error_type: &'static str, description: &'static str) -> Self {
        Self {
            error_type,
            description,
            details: PhantomData,
        }
    }

    /// Returns the error type.
    #[must_use]
    pub const fn error_type(&self) -> &'static str {
        self.error_type
    }

    /// Returns what went wrong where the kind fails so.
    #[must_use]
    pub const fn description(&self) -> &'static str {
        self.description
    }

    /// Returns the failure of an attempt, of this error type, with its message, whether another attempt could help, and the details as they are written, or what kept them from being written.
    fn failed_as(&self, message: String, retryable: Retryable, details: Given) -> Failed {
        Failed {
            said: Box::new(Said {
                error_type: self.error_type.to_owned(),
                message,
                retryable,
                details,
                retry_after: None,
            }),
        }
    }
}

impl StatedFailure<NoDetails> {
    /// Returns the failure of an attempt, of this error type, with no details.
    ///
    /// The message is text for a person: nothing decides by it, and it holds no secret, which is the code's rule to keep (worker §2).
    #[must_use]
    pub fn failed(&self, message: impl Into<String>, retryable: Retryable) -> Failed {
        self.failed_as(message.into(), retryable, Given::None)
    }
}

impl<D: Serialize> StatedFailure<D> {
    /// Returns the failure of an attempt, of this error type, with its details.
    ///
    /// The message is text for a person: nothing decides by it, and it holds no secret, which is the code's rule to keep (worker §2).
    #[must_use]
    pub fn failed_with(
        &self,
        message: impl Into<String>,
        retryable: Retryable,
        details: &D,
    ) -> Failed {
        let details = match serde_json::to_value(details) {
            Ok(written) => Given::Written(written),
            Err(error) => Given::Unwritten(error.to_string()),
        };
        self.failed_as(message.into(), retryable, details)
    }
}

impl<D> Clone for StatedFailure<D> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<D> Copy for StatedFailure<D> {}

impl<D> fmt::Debug for StatedFailure<D> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StatedFailure")
            .field("error_type", &self.error_type)
            .field("description", &self.description)
            .finish()
    }
}

/// Whether another attempt could help an attempt that failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Retryable {
    /// Another attempt could help.
    Yes,
    /// Another attempt could not help.
    No,
}

/// Returns the failure of an error type that the library makes, with its message and its details; it asks no wait. Whether another attempt could help is what the type's row of errors §3.1 says in its last column, as `EngineErrorType::another_attempt` gives it.
pub(crate) fn made(
    error_type: EngineErrorType,
    message: String,
    details: Option<Map<String, Value>>,
) -> Failure {
    Failure {
        error: Error {
            error_type: error_type.error_type(),
            message,
            details,
        },
        retryable: error_type
            .another_attempt()
            .and_then(AnotherAttempt::retryable)
            == Some(true),
        retry_after_seconds: None,
    }
}

/// The details that a failure holds: none, their JSON, or what kept serde from writing them.
#[derive(Clone, Debug, PartialEq)]
enum Given {
    /// The error holds no details.
    None,
    /// The details, as serde wrote them.
    Written(Value),
    /// What serde said where it could not write them.
    Unwritten(String),
}

/// The failure of an attempt that a kind's handler gives back: of an error type that the kind states, with a message, whether another attempt could help, its details, and how long to wait before another.
#[derive(Clone, Debug, PartialEq)]
pub struct Failed {
    /// What the failure says, held apart so that a handler's result stays small.
    said: Box<Said>,
}

/// What a failure says.
#[derive(Clone, Debug, PartialEq)]
struct Said {
    /// The error type.
    error_type: String,
    /// Text for a person.
    message: String,
    /// Whether another attempt could help.
    retryable: Retryable,
    /// The error's details.
    details: Given,
    /// How long to wait before another attempt, where the code knows.
    retry_after: Option<Duration>,
}

impl Failed {
    /// Returns the failure with how long to wait before another attempt, where the code knows,
    /// held to the longest wait that a failure states (types §2.6), 2^53 − 1 seconds.
    #[must_use]
    pub fn retry_after(mut self, wait: Duration) -> Self {
        self.said.retry_after = Some(wait.min(LONGEST_WAIT));
        self
    }

    /// Returns the error type.
    #[must_use]
    pub fn error_type(&self) -> &str {
        &self.said.error_type
    }

    /// Returns the message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.said.message
    }

    /// Returns whether another attempt could help.
    #[must_use]
    pub fn retryable(&self) -> Retryable {
        self.said.retryable
    }

    /// Returns the details as JSON, or none where the error holds none or serde could not write them.
    #[must_use]
    pub fn details(&self) -> Option<&Value> {
        match &self.said.details {
            Given::Written(written) => Some(written),
            Given::None | Given::Unwritten(_) => None,
        }
    }

    /// Returns what serde said where it could not write the details, or none.
    #[must_use]
    pub fn unwritten(&self) -> Option<&str> {
        match &self.said.details {
            Given::Unwritten(said) => Some(said),
            Given::None | Given::Written(_) => None,
        }
    }

    /// Returns how long to wait before another attempt, or none.
    #[must_use]
    pub fn wait(&self) -> Option<Duration> {
        self.said.retry_after
    }
}

impl fmt::Display for Failed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.said.error_type, self.said.message)
    }
}

impl std::error::Error for Failed {}
