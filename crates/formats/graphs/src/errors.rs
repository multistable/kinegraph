// SPDX-License-Identifier: Apache-2.0
//! The error types that the engine makes (errors §3): one closed set, with what the rule for retries may do after each and which of them a failure may name.
//!
//! Each case is written as its page writes it, once, by serde's rename, and read back only from that word. A kind's own error type is none of them: it stays an open [`ErrorType`], and [`EngineErrorType::of`] tells the two apart.

use std::fmt;

use serde::de::IntoDeserializer as _;
use serde::de::value::{Error as Unread, StrDeserializer};
use serde::{Deserialize, Serialize};

use crate::ErrorType;

/// An error type that the engine, a runner, a worker's library, the library of a mounted process or a provider makes, as the four tables of errors §3 name them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EngineErrorType {
    /// The engine had no beat for 90 seconds (errors §3.1).
    #[serde(rename = "attempt.lost")]
    AttemptLost,
    /// The attempt had not ended by its deadline (errors §3.1).
    #[serde(rename = "attempt.timed_out")]
    AttemptTimedOut,
    /// No worker took the attempt in time (errors §3.1).
    #[serde(rename = "attempt.no_worker")]
    AttemptNoWorker,
    /// The kind is mounted under a runner that is not the server's (errors §3.1).
    #[serde(rename = "attempt.no_runner")]
    AttemptNoRunner,
    /// The kind's code ended in an error that it did not give as a failure, and its library caught it (errors §3.1).
    #[serde(rename = "attempt.crashed")]
    AttemptCrashed,
    /// The work of a mounted process ended while its firing was open (errors §3.1).
    #[serde(rename = "closing.missing")]
    ClosingMissing,
    /// A result did not pass a schema, or a turn's result asked for what it may not (errors §3.1).
    #[serde(rename = "result.violated")]
    ResultViolated,
    /// A failure did not pass (errors §3.1).
    #[serde(rename = "failure.violated")]
    FailureViolated,
    /// The library found no value of a secret that the configuration reads (errors §3.1).
    #[serde(rename = "secret.not_found")]
    SecretNotFound,
    /// The provider knows no connection of the name that the node gives (errors §3.1).
    #[serde(rename = "connection.not_found")]
    ConnectionNotFound,
    /// The node's configuration does not pass its kind's schema (errors §3.1).
    #[serde(rename = "config.violated")]
    ConfigViolated,
    /// An expression of the node failed as it ran, or a guard gave no boolean (errors §3.1).
    #[serde(rename = "expression.failed")]
    ExpressionFailed,
    /// A value that the engine worked out for a port, or an emission that closes a firing, does not pass what it is held to (errors §3.1).
    #[serde(rename = "emission.violated")]
    EmissionViolated,
    /// More items failed than the collect tolerates (errors §3.1).
    #[serde(rename = "collect.tolerance_exceeded")]
    CollectToleranceExceeded,
    /// A call closed on `failed`: no workflow of that name is live (errors §3.1, kinds §5).
    #[serde(rename = "call.not_live")]
    CallNotLive,
    /// A call closed on `failed`: the callee has no `on_call` trigger (errors §3.1, kinds §5).
    #[serde(rename = "call.not_callable")]
    CallNotCallable,
    /// A call closed on `failed`: its `arguments` do not pass the callee's input schema (errors §3.1, kinds §5).
    #[serde(rename = "call.arguments_violated")]
    CallArgumentsViolated,
    /// A call closed on `failed`: the call would nest deeper than 5 (errors §3.1, kinds §5).
    #[serde(rename = "call.too_deep")]
    CallTooDeep,
    /// A call closed on `failed`: the called run ended in any way other than `completed` (errors §3.1, kinds §5).
    #[serde(rename = "call.not_completed")]
    CallNotCompleted,
    /// The firing was still running when its run ended (errors §3.1).
    #[serde(rename = "run.ended")]
    RunEnded,
    /// The node before the collect is `upstream_failed` for the item (errors §3.2).
    #[serde(rename = "item.upstream_failed")]
    ItemUpstreamFailed,
    /// No node before the collect fired for the item (errors §3.2).
    #[serde(rename = "item.skipped")]
    ItemSkipped,
    /// A firing failed, or a node that stays open closed on its `failed` port, and nothing answered for it (errors §3.3).
    #[serde(rename = "run.unanswered_failure")]
    RunUnansweredFailure,
    /// Nothing more could happen and a firing was still pending (errors §3.3).
    #[serde(rename = "run.stalled")]
    RunStalled,
    /// The run would complete and its output could not be worked out (errors §3.3).
    #[serde(rename = "run.no_output")]
    RunNoOutput,
    /// The engine itself could not go on, and the run's runner wrote the ending (errors §3.3).
    #[serde(rename = "engine.failed")]
    EngineFailed,
    /// The record showed the run as running, and Temporal no longer had it (errors §3.3).
    #[serde(rename = "engine.lost")]
    EngineLost,
    /// An upkeep's result held nothing for a subscription that its job asked for (errors §3.4).
    #[serde(rename = "subscription.no_result")]
    SubscriptionNoResult,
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
    /// Every error type that the engine makes, in the order of errors §3's tables.
    pub const ALL: [Self; 28] = [
        Self::AttemptLost,
        Self::AttemptTimedOut,
        Self::AttemptNoWorker,
        Self::AttemptNoRunner,
        Self::AttemptCrashed,
        Self::ClosingMissing,
        Self::ResultViolated,
        Self::FailureViolated,
        Self::SecretNotFound,
        Self::ConnectionNotFound,
        Self::ConfigViolated,
        Self::ExpressionFailed,
        Self::EmissionViolated,
        Self::CollectToleranceExceeded,
        Self::CallNotLive,
        Self::CallNotCallable,
        Self::CallArgumentsViolated,
        Self::CallTooDeep,
        Self::CallNotCompleted,
        Self::RunEnded,
        Self::ItemUpstreamFailed,
        Self::ItemSkipped,
        Self::RunUnansweredFailure,
        Self::RunStalled,
        Self::RunNoOutput,
        Self::EngineFailed,
        Self::EngineLost,
        Self::SubscriptionNoResult,
    ];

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
        let word: StrDeserializer<'_, Unread> = error_type.0.as_str().into_deserializer();
        Self::deserialize(word).ok()
    }

    /// Returns this error type as the open [`ErrorType`] that an error holds.
    #[must_use]
    pub fn error_type(self) -> ErrorType {
        ErrorType(self.to_string())
    }

    /// Returns what the rule for retries may do after an attempt that settled with this error type, or none where errors §3.1's last column is empty, since such an error settles no attempt.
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

impl fmt::Display for EngineErrorType {
    /// Writes the error type's word, as serde writes it.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(formatter)
    }
}
