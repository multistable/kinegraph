// SPDX-License-Identifier: Apache-2.0
//! The error types that the engine makes (errors §3): the set that this build makes, to which a later build may add one (API §9), with what the rule for retries may do after each, which of them a failure may name, and which a failure that the engine made of an attempt may name; and of which kinds an attempt at a node's work can fail with an error type ([`FailsAnAttempt`], errors §5).
//!
//! One list makes the set, [`EngineErrorType::ALL`] and each case's word, so that none of them holds a case that another lacks. Each case is written as its page writes it, by [`Display`](fmt::Display) and [`EngineErrorType::error_type`], and read back only from that word, by [`EngineErrorType::of`]: neither goes through a serializer, and nothing here reads or writes the set as JSON. A kind's own error type is none of them: it stays an open [`ErrorType`], and `of` tells the two apart.

use std::fmt;

use crate::ErrorType;

/// Makes the set from one list of its cases, each with its doc line and its word: the enum, [`EngineErrorType::ALL`] in the list's order, and the word of each case.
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
    /// No worker that carries its kind and version was handed the attempt in its `timeout_seconds`; or, under the Temporal runner, a worker that does not carry them was handed it, and Temporal's library failed it (errors §3.1).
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
    /// The configuration of the node, or of a job that a process asked for, does not pass its kind's schema, or a value's bound; or a turn's `with` gives a field or a position that machine §5.11 does not let it give (errors §3.1).
    ConfigViolated = "config.violated",
    /// The library found that the kind's own types refuse what the work is given (errors §3.1, worker §2).
    GivenViolated = "given.violated",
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

impl AnotherAttempt {
    /// Returns what a failure of an error type of this row says in `retryable`: true where another attempt may be made, false where none is made, and none where the row leaves it to the failure.
    #[must_use]
    pub const fn retryable(self) -> Option<bool> {
        match self {
            Self::Allowed => Some(true),
            Self::NotAllowed => Some(false),
            Self::AsTheFailureSaid => None,
        }
    }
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
            | Self::ResultViolated
            | Self::GivenViolated => Some(AnotherAttempt::Allowed),
            Self::AttemptNoRunner
            | Self::ClosingMissing
            | Self::SecretNotFound
            | Self::ConnectionNotFound => Some(AnotherAttempt::NotAllowed),
            Self::FailureViolated => Some(AnotherAttempt::AsTheFailureSaid),
            Self::ConfigViolated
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
            | Self::GivenViolated => true,
            Self::AttemptLost
            | Self::AttemptTimedOut
            | Self::AttemptNoWorker
            | Self::AttemptNoRunner
            | Self::ClosingMissing
            | Self::ResultViolated
            | Self::FailureViolated
            | Self::ConfigViolated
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

    /// Returns whether a failure that the engine made of an attempt may name this error type (machine §2): the three with which the engine settles as failed an attempt that no worker ended (worker §4); `attempt.no_runner`, with which a runner settles the attempt at the work of a process that is mounted under another (local runner §3); and the two with which the engine fails an attempt whose result or failure did not pass (errors §4). The four of [`Self::in_a_failure`] reach the engine in a failure that it judges, and `closing.missing` is the error of a firing whose attempt settled with nothing (machine §5.3), so no made failure names one of those.
    #[must_use]
    pub const fn in_a_made_failure(self) -> bool {
        match self {
            Self::AttemptLost
            | Self::AttemptTimedOut
            | Self::AttemptNoWorker
            | Self::AttemptNoRunner
            | Self::ResultViolated
            | Self::FailureViolated => true,
            Self::AttemptCrashed
            | Self::SecretNotFound
            | Self::ConnectionNotFound
            | Self::ConfigViolated
            | Self::GivenViolated
            | Self::ClosingMissing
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

/// Of which kinds an attempt at a node's work can fail with an error type, as errors §5 says it of an entry of `non_retryable_error_types` and of a stand-in's `error`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailsAnAttempt {
    /// Of every kind: a type of errors §3.1 whose last column is not empty, but for the three below, which the engine, a runner, a worker's library or a provider makes of an attempt at any kind's work.
    OfEveryKind,
    /// Of a kind that takes a connection (providers §3): `connection.not_found`.
    OfAKindThatTakesAConnection,
    /// Of a kind that states it among its failures (errors §4): a type that the engine does not make.
    OfAKindThatStatesIt,
    /// Of no kind: `attempt.no_runner` and `closing.missing`, which are made for a mounted process alone, which takes no `retry`; and every type whose last column of errors §3.1 is empty, or that another table of errors §3 holds, since it settles no attempt.
    OfNoKind,
}

impl ErrorType {
    /// Returns of which kinds an attempt at a node's work can fail with this error type (errors §5): of every kind, a type of errors §3.1 whose last column is not empty; of a kind that takes a connection, `connection.not_found`; of a kind that states it, a type that the engine does not make; and of no kind, the two of a mounted process and every other type that the engine makes.
    ///
    /// The engine's types are told apart first, so a type that the engine makes is never of a kind that states it, whatever a kind states.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::{ErrorType, FailsAnAttempt};
    ///
    /// let fails = |word: &str| ErrorType(word.to_owned()).fails_an_attempt();
    /// assert_eq!(fails("attempt.timed_out"), FailsAnAttempt::OfEveryKind);
    /// assert_eq!(fails("connection.not_found"), FailsAnAttempt::OfAKindThatTakesAConnection);
    /// assert_eq!(fails("shop.busy"), FailsAnAttempt::OfAKindThatStatesIt);
    /// assert_eq!(fails("attempt.no_runner"), FailsAnAttempt::OfNoKind);
    /// assert_eq!(fails("run.ended"), FailsAnAttempt::OfNoKind);
    /// ```
    #[must_use]
    pub fn fails_an_attempt(&self) -> FailsAnAttempt {
        let Some(engine_type) = EngineErrorType::of(self) else {
            return FailsAnAttempt::OfAKindThatStatesIt;
        };
        match engine_type {
            EngineErrorType::AttemptNoRunner | EngineErrorType::ClosingMissing => {
                FailsAnAttempt::OfNoKind
            }
            EngineErrorType::ConnectionNotFound => FailsAnAttempt::OfAKindThatTakesAConnection,
            EngineErrorType::AttemptLost
            | EngineErrorType::AttemptTimedOut
            | EngineErrorType::AttemptNoWorker
            | EngineErrorType::AttemptCrashed
            | EngineErrorType::ResultViolated
            | EngineErrorType::FailureViolated
            | EngineErrorType::SecretNotFound
            | EngineErrorType::ConfigViolated
            | EngineErrorType::GivenViolated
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
            | EngineErrorType::SubscriptionNoResult => match engine_type.another_attempt() {
                Some(_) => FailsAnAttempt::OfEveryKind,
                None => FailsAnAttempt::OfNoKind,
            },
        }
    }
}

impl fmt::Display for EngineErrorType {
    /// Writes the error type's word, as errors §3 writes it.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.word())
    }
}
