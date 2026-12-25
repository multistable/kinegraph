// SPDX-License-Identifier: Apache-2.0
//! An attempt's limits (worker §4): past its wait, its 90 seconds with no beat or its deadline, the engine settles it as failed, with the failure that [`Limit::made`] gives. Which of them an attempt passes first, and at which instant, is worked out here alone: as a step opens it, as it is handed out and at each beat. An adapter keeps what these functions give, and works out no limit of its own.

use std::num::NonZeroU32;
use std::time::Duration;

use graphs::EngineErrorType;
use runs::record::Worker;
use runs::{Attempt, Error, Failure, Instant, Made};

/// How long an attempt that a worker was handed may go with no beat: "An attempt with no beat for 90 seconds, counted from the instant at which it was handed out and then from its latest beat, is *lost*" (worker §4).
pub const LOST_AFTER: Duration = Duration::from_secs(90);

/// A limit of an attempt, past which the engine settles it as failed (worker §4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    /// It waited for a worker for its `timeout_seconds`, counted from its `ready_at`.
    Wait,
    /// It went [`LOST_AFTER`] with no beat, from its hand-out to a worker or from its latest beat.
    Lost,
    /// Its deadline came: its hand-out, and its `timeout_seconds` after it.
    Deadline,
}

impl Limit {
    /// Returns the engine's error type with which an attempt past this limit is settled (errors §3.1): `attempt.no_worker`, `attempt.lost` and `attempt.timed_out`.
    #[must_use]
    pub const fn error_type(self) -> EngineErrorType {
        match self {
            Self::Wait => EngineErrorType::AttemptNoWorker,
            Self::Lost => EngineErrorType::AttemptLost,
            Self::Deadline => EngineErrorType::AttemptTimedOut,
        }
    }

    /// Returns the failure that the engine makes of an attempt past this limit (errors §3.1): its [`Limit::error_type`], a message with no value in it, no details, and another attempt allowed, as the type's row says.
    ///
    /// None where [`Made::new`], the one maker of a [`Made`], refuses that failure, which it does for none of the three limits: held by `each_limit_gives_the_engine_s_failure_of_its_error_type`.
    #[must_use]
    pub fn made(self) -> Option<Made> {
        let message = match self {
            Self::Wait => "No worker was handed the attempt in its `timeout_seconds`.".to_owned(),
            Self::Lost => format!("No beat came for {} seconds.", LOST_AFTER.as_secs()),
            Self::Deadline => "The attempt had not ended by its deadline.".to_owned(),
        };
        Made::new(Failure {
            error: Error {
                error_type: self.error_type().error_type(),
                message,
                details: None,
            },
            retryable: true,
            retry_after_seconds: None,
        })
        .ok()
    }
}

/// The limit that an attempt passes first, and its instant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FirstLimit {
    /// Which limit.
    pub limit: Limit,
    /// Its instant.
    pub at: Instant,
}

impl FirstLimit {
    /// Returns the first limit of `attempt` while it waits: its wait, its `timeout_seconds` after its `not_before`, which its record writes as `ready_at` (worker §4, record §2.3).
    #[must_use]
    pub fn waiting(attempt: &Attempt) -> Self {
        Self {
            limit: Limit::Wait,
            at: after(attempt.not_before, attempt.timeout_seconds),
        }
    }

    /// Returns the first limit of an attempt of `timeout_seconds` that is handed out at `at`, to `worker` where one is handed it. Of one handed to a worker, the earlier of its 90 seconds with no beat and its deadline; where the two are at one instant, its deadline, which no beat moves, so that which limit it passed does not turn on when its beats came. Of one handed to no worker, as the server's own work is, its deadline alone (local §4: "It ends by its deadline as any attempt does"), since no beat is asked of it.
    #[must_use]
    pub fn handed_out(worker: Option<&Worker>, at: Instant, timeout_seconds: NonZeroU32) -> Self {
        match worker {
            Some(_) => Self::held(at, at, timeout_seconds),
            None => Self {
                limit: Limit::Deadline,
                at: deadline(at, timeout_seconds),
            },
        }
    }

    /// Returns this first limit after a beat at `at` of an attempt of `timeout_seconds` that was handed out at `handed_out_at`. A beat moves the 90 seconds and no other limit, and they are counted from the later of its hand-out's instant and its latest beat's: where this is [`Limit::Lost`], it becomes the later of its instant and `at` and 90 seconds, or the deadline where that is at or past it, as [`FirstLimit::handed_out`] says; a beat at an instant before the latest's leaves it as it is, so that beats given in either order keep one limit. A wait or a deadline is given as it is: of an attempt handed to a worker, a deadline is first only where the latest beat's 90 seconds were at or past it, and of one handed to no worker it is its only limit.
    #[must_use]
    pub fn beaten(self, handed_out_at: Instant, at: Instant, timeout_seconds: NonZeroU32) -> Self {
        match self.limit {
            Limit::Lost if at.later_by(LOST_AFTER) > self.at => {
                Self::held(handed_out_at, at, timeout_seconds)
            }
            Limit::Wait | Limit::Lost | Limit::Deadline => self,
        }
    }

    /// Returns the first limit of an attempt of `timeout_seconds` handed out to a worker at `handed_out_at`, whose latest beat is `beat`.
    fn held(handed_out_at: Instant, beat: Instant, timeout_seconds: NonZeroU32) -> Self {
        let lost = beat.later_by(LOST_AFTER);
        let deadline = deadline(handed_out_at, timeout_seconds);
        if lost < deadline {
            Self {
                limit: Limit::Lost,
                at: lost,
            }
        } else {
            Self {
                limit: Limit::Deadline,
                at: deadline,
            }
        }
    }
}

/// Returns the deadline of an attempt of `timeout_seconds` handed out at `handed_out_at`: "the instant at which the attempt was handed out and its `timeout_seconds` after it" (worker §4), the last instant where that is past it.
#[must_use]
pub fn deadline(handed_out_at: Instant, timeout_seconds: NonZeroU32) -> Instant {
    after(handed_out_at, timeout_seconds)
}

/// Returns the instant `timeout_seconds` after `at`, the last instant where that is past it.
fn after(at: Instant, timeout_seconds: NonZeroU32) -> Instant {
    at.later_by(Duration::from_secs(u64::from(timeout_seconds.get())))
}
