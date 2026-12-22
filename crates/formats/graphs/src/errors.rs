// SPDX-License-Identifier: Apache-2.0
//! The error types that the engine makes (errors §3): one closed set, with what the rule for retries may do after each and which of them a failure may name; and which error types an attempt at a node's work can fail with (errors §5).
//!
//! One list makes the set, [`EngineErrorType::ALL`] and each case's word, so that none of them holds a case that another lacks. Each case is written as its page writes it, by [`Display`](fmt::Display) and [`EngineErrorType::error_type`], and read back only from that word, by [`EngineErrorType::of`]: neither goes through a serializer, and nothing here reads or writes the set as JSON. A kind's own error type is none of them: it stays an open [`ErrorType`], and `of` tells the two apart.

use std::collections::BTreeMap;
use std::fmt;

use crate::{ConnectionField, ErrorType, StatedFailure};

/// Makes the closed set from one list of its cases, each with its doc line and its word: the enum, [`EngineErrorType::ALL`] in the list's order, and the word of each case.
macro_rules! engine_error_types {
    ($($(#[$doc:meta])* $case:ident = $word:literal,)*) => {
        /// An error type that the engine, a runner, a worker's library, the library of a mounted process or a provider makes, as the four tables of errors §3 name them.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum EngineErrorType {
            $($(#[$doc])* $case,)*
        }

        impl EngineErrorType {
            /// Every error type that the engine makes, in the order of errors §3's tables.
            pub const ALL: [Self; [$($word,)*].len()] = [$(Self::$case,)*];

            /// Returns the error type's word, as errors §3 writes it.
            const fn word(self) -> &'static str {
                match self {
                    $(Self::$case => $word,)*
                }
            }
        }
    };
}

engine_error_types! {
    /// The engine had no beat for the time that worker §4 gives (errors §3.1).
    AttemptLost = "attempt.lost",
    /// The attempt had not ended by its deadline (errors §3.1).
    AttemptTimedOut = "attempt.timed_out",
    /// No worker took the attempt in time (errors §3.1).
    AttemptNoWorker = "attempt.no_worker",
    /// The kind is mounted under a runner that is not the server's (errors §3.1).
    AttemptNoRunner = "attempt.no_runner",
    /// The kind's code ended in an error that it did not give as a failure, and its library caught it (errors §3.1).
    AttemptCrashed = "attempt.crashed",
    /// The work of a mounted process ended while its firing was open (errors §3.1).
    ClosingMissing = "closing.missing",
    /// A result did not pass a schema, or a turn's result asked for what it may not (errors §3.1).
    ResultViolated = "result.violated",
    /// A failure did not pass (errors §3.1).
    FailureViolated = "failure.violated",
    /// The library found no value of a secret that the configuration reads (errors §3.1).
    SecretNotFound = "secret.not_found",
    /// The provider knows no connection of the name that the node gives (errors §3.1).
    ConnectionNotFound = "connection.not_found",
    /// The configuration of the node, or of a job that a process asked for, does not pass its kind's schema; or a turn's `with` gives a field or a position that machine §5.11 does not let it give (errors §3.1).
    ConfigViolated = "config.violated",
    /// An expression of the node failed as it ran, or a guard gave no boolean (errors §3.1).
    ExpressionFailed = "expression.failed",
    /// A value that the engine worked out for a port, or an emission that arrives as an occurrence of its own and closes a firing, does not pass what it is held to (errors §3.1).
    EmissionViolated = "emission.violated",
    /// More items failed than the collect tolerates (errors §3.1).
    CollectToleranceExceeded = "collect.tolerance_exceeded",
    /// A call closed on `failed`: no workflow of that name is live (errors §3.1, kinds §5).
    CallNotLive = "call.not_live",
    /// A call closed on `failed`: the callee has no `on_call` trigger (errors §3.1, kinds §5).
    CallNotCallable = "call.not_callable",
    /// A call closed on `failed`: its `arguments` do not pass the callee's input schema (errors §3.1, kinds §5).
    CallArgumentsViolated = "call.arguments_violated",
    /// A call closed on `failed`: the call would nest deeper than foundations §2.6 lets calls nest (errors §3.1, kinds §5).
    CallTooDeep = "call.too_deep",
    /// A call closed on `failed`: the called run ended in any way other than `completed` (errors §3.1, kinds §5).
    CallNotCompleted = "call.not_completed",
    /// The firing was still running when its run ended (errors §3.1).
    RunEnded = "run.ended",
    /// The node before the collect is `upstream_failed` for the item (errors §3.2).
    ItemUpstreamFailed = "item.upstream_failed",
    /// No node before the collect fired for the item (errors §3.2).
    ItemSkipped = "item.skipped",
    /// A firing failed, or a node that stays open closed on its `failed` port, and nothing answered for it (errors §3.3).
    RunUnansweredFailure = "run.unanswered_failure",
    /// Nothing more could happen and a firing was not settled (errors §3.3).
    RunStalled = "run.stalled",
    /// The run would complete and its output could not be worked out (errors §3.3).
    RunNoOutput = "run.no_output",
    /// The engine itself could not go on, and the run's runner wrote the ending (errors §3.3).
    EngineFailed = "engine.failed",
    /// The record showed the run as running, and Temporal no longer had it (errors §3.3).
    EngineLost = "engine.lost",
    /// An upkeep's result held nothing for a subscription that its job asked for (errors §3.4).
    SubscriptionNoResult = "subscription.no_result",
}

/// What the rule for retries may do after an attempt that settled with an error type (errors §3.1's last column; machine §5.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnotherAttempt {
    /// Another attempt may be made.
    Allowed,
    /// No other attempt is made.
    NotAllowed,
    /// As the failure that did not pass said of another attempt.
    AsTheFailureSaid,
}

impl EngineErrorType {
    /// Returns the engine's error type that `error_type` names, or none where it is not one of them, as a kind's own is not.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::{EngineErrorType, ErrorType};
    ///
    /// let crashed = ErrorType("attempt.crashed".to_owned());
    /// assert_eq!(EngineErrorType::of(&crashed), Some(EngineErrorType::AttemptCrashed));
    /// assert_eq!(EngineErrorType::of(&ErrorType("shop.busy".to_owned())), None);
    /// ```
    #[must_use]
    pub fn of(error_type: &ErrorType) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|case| case.word() == error_type.0)
    }

    /// Returns this error type as the open [`ErrorType`] that an error holds.
    #[must_use]
    pub fn error_type(self) -> ErrorType {
        ErrorType(self.to_string())
    }

    /// Returns what the rule for retries may do after an attempt that settled with this error type, or none where errors §3.1's last column is empty or the type is of another table, since such an error settles no attempt.
    #[must_use]
    pub const fn another_attempt(self) -> Option<AnotherAttempt> {
        match self {
            Self::AttemptLost
            | Self::AttemptTimedOut
            | Self::AttemptNoWorker
            | Self::AttemptCrashed
            | Self::ResultViolated => Some(AnotherAttempt::Allowed),
            Self::AttemptNoRunner
            | Self::ClosingMissing
            | Self::SecretNotFound
            | Self::ConnectionNotFound
            | Self::ConfigViolated => Some(AnotherAttempt::NotAllowed),
            Self::FailureViolated => Some(AnotherAttempt::AsTheFailureSaid),
            Self::ExpressionFailed
            | Self::EmissionViolated
            | Self::CollectToleranceExceeded
            | Self::CallNotLive
            | Self::CallNotCallable
            | Self::CallArgumentsViolated
            | Self::CallTooDeep
            | Self::CallNotCompleted
            | Self::RunEnded
            | Self::ItemUpstreamFailed
            | Self::ItemSkipped
            | Self::RunUnansweredFailure
            | Self::RunStalled
            | Self::RunNoOutput
            | Self::EngineFailed
            | Self::EngineLost
            | Self::SubscriptionNoResult => None,
        }
    }

    /// Returns whether a failure may name this error type though the kind states it not: the four that a worker's library, the library of a mounted process or a provider makes (errors §4).
    #[must_use]
    pub const fn in_a_failure(self) -> bool {
        match self {
            Self::AttemptCrashed
            | Self::SecretNotFound
            | Self::ConnectionNotFound
            | Self::ConfigViolated => true,
            Self::AttemptLost
            | Self::AttemptTimedOut
            | Self::AttemptNoWorker
            | Self::AttemptNoRunner
            | Self::ClosingMissing
            | Self::ResultViolated
            | Self::FailureViolated
            | Self::ExpressionFailed
            | Self::EmissionViolated
            | Self::CollectToleranceExceeded
            | Self::CallNotLive
            | Self::CallNotCallable
            | Self::CallArgumentsViolated
            | Self::CallTooDeep
            | Self::CallNotCompleted
            | Self::RunEnded
            | Self::ItemUpstreamFailed
            | Self::ItemSkipped
            | Self::RunUnansweredFailure
            | Self::RunStalled
            | Self::RunNoOutput
            | Self::EngineFailed
            | Self::EngineLost
            | Self::SubscriptionNoResult => false,
        }
    }
}

impl ErrorType {
    /// Returns whether an attempt at the work of a node of a kind can fail with this error type, by what the kind states: `failures`, its failures, none where it states none, and `connection`, whether a node of it names a connection (errors §5, providers §3).
    ///
    /// It can fail with a type that the kind states, and with one of errors §3.1 whose last column is not empty, but for `attempt.no_runner` and `closing.missing`, which are made for a mounted process alone, and for `connection.not_found` where the kind takes no connection. A stand-in's `error` names such a type (scenario §2), and so does each entry of `non_retryable_error_types` (document §2).
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::{ConnectionField, ErrorType};
    ///
    /// let error_type = |word: &str| ErrorType(word.to_owned());
    /// assert!(error_type("attempt.timed_out").fails_an_attempt(None, None));
    /// assert!(!error_type("attempt.no_runner").fails_an_attempt(None, None));
    /// assert!(!error_type("connection.not_found").fails_an_attempt(None, None));
    /// assert!(error_type("connection.not_found").fails_an_attempt(None, Some(ConnectionField::Optional)));
    /// assert!(!error_type("shop.busy").fails_an_attempt(None, None));
    /// ```
    #[must_use]
    pub fn fails_an_attempt(
        &self,
        failures: Option<&BTreeMap<Self, StatedFailure>>,
        connection: Option<ConnectionField>,
    ) -> bool {
        failures.is_some_and(|failures| failures.contains_key(self))
            || EngineErrorType::of(self).is_some_and(|made| match made {
                EngineErrorType::AttemptNoRunner | EngineErrorType::ClosingMissing => false,
                EngineErrorType::ConnectionNotFound => connection.is_some(),
                EngineErrorType::AttemptLost
                | EngineErrorType::AttemptTimedOut
                | EngineErrorType::AttemptNoWorker
                | EngineErrorType::AttemptCrashed
                | EngineErrorType::ResultViolated
                | EngineErrorType::FailureViolated
                | EngineErrorType::SecretNotFound
                | EngineErrorType::ConfigViolated
                | EngineErrorType::ExpressionFailed
                | EngineErrorType::EmissionViolated
                | EngineErrorType::CollectToleranceExceeded
                | EngineErrorType::CallNotLive
                | EngineErrorType::CallNotCallable
                | EngineErrorType::CallArgumentsViolated
                | EngineErrorType::CallTooDeep
                | EngineErrorType::CallNotCompleted
                | EngineErrorType::RunEnded
                | EngineErrorType::ItemUpstreamFailed
                | EngineErrorType::ItemSkipped
                | EngineErrorType::RunUnansweredFailure
                | EngineErrorType::RunStalled
                | EngineErrorType::RunNoOutput
                | EngineErrorType::EngineFailed
                | EngineErrorType::EngineLost
                | EngineErrorType::SubscriptionNoResult => made.another_attempt().is_some(),
            })
    }
}

impl fmt::Display for EngineErrorType {
    /// Writes the error type's word, as errors §3 writes it.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.word())
    }
}
