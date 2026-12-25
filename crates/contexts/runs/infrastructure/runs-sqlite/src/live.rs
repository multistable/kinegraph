// SPDX-License-Identifier: Apache-2.0
//! The module of the local runner's own port: [`KeptLiveRuns`] over the tables of what a live run goes on from, `runs_occurrences`, `runs_progress`, `runs_attempts` and `runs_timers`, beside what the store's module keeps of every run. Every statement of those four tables is this module's; it reads and writes the store's tables through the store's functions over its own transaction, and the store calls [`cleared`] as a run ends.
//!
//! Each write of the port is one transaction that takes the write lock at its start (local §3, J1). A step and a hand-out read, through the store, the run's digest and ended mark; then this module's rows; then they write the record through the store, made only from the number that the store holds; then their own rows; and, where a step ends the run, the store's end of it, which clears this module's rows. A beat writes no record and reads no table of the store's: an attempt with no text is one of a run that ended. A recording of a settlement or of a firing writes no record: its statements, in their order, are the crate's head's, under "The calls". Each read of more than one statement is one transaction that reads one state of the database.

mod instants;
mod limits;
mod reading;
mod writing;

use std::future::{Future, ready};
use std::num::NonZeroU64;

use access::Space;
use graphs::KindAndVersion;
use kept_live_runs::{
    HandOut, KeptAttempt, KeptLiveRuns, Limits, LiveRun, NotBeaten, NotFired, NotHandedOut,
    NotRead, NotSettled, NotStepped, Occurrences, ReadyAttempts, StepWrite, Timers,
};
use runs::{AttemptKey, Instant, MaxJobs, RunId, Settled, TimerKey};

use crate::Tables;

pub(crate) use self::writing::cleared;

impl KeptLiveRuns for Tables {
    fn live(&self) -> impl Future<Output = Result<Vec<LiveRun>, NotRead>> + Send {
        ready(
            self.connection()
                .and_then(|mut connection| reading::live(&mut connection)),
        )
    }

    fn occurrences(
        &self,
        space: &Space,
        run: &RunId,
    ) -> impl Future<Output = Result<Occurrences, NotRead>> + Send {
        ready(
            self.connection()
                .and_then(|mut connection| reading::occurrences(&mut connection, space, run)),
        )
    }

    fn step(
        &self,
        space: &Space,
        step: &StepWrite,
    ) -> impl Future<Output = Result<(), NotStepped>> + Send {
        ready(
            self.connection()
                .and_then(|mut connection| writing::stepped(&mut connection, space, step))
                .unwrap_or_else(|not_read| Err(not_stepped(not_read))),
        )
    }

    fn record_settled(
        &self,
        space: &Space,
        run: &RunId,
        key: &AttemptKey,
        settled: &Settled,
        now: Instant,
    ) -> impl Future<Output = Result<NonZeroU64, NotSettled>> + Send {
        ready(
            self.connection()
                .and_then(|mut connection| {
                    writing::settled(&mut connection, space, run, (key, settled), now)
                })
                .unwrap_or_else(|not_read| Err(not_settled(not_read))),
        )
    }

    fn record_fired(
        &self,
        space: &Space,
        run: &RunId,
        key: &TimerKey,
        now: Instant,
    ) -> impl Future<Output = Result<NonZeroU64, NotFired>> + Send {
        ready(
            self.connection()
                .and_then(|mut connection| writing::fired(&mut connection, space, run, key, now))
                .unwrap_or_else(|not_read| Err(not_fired(not_read))),
        )
    }

    fn timers(&self, until: Instant) -> impl Future<Output = Result<Timers, NotRead>> + Send {
        ready(
            self.connection()
                .and_then(|mut connection| reading::timers(&mut connection, until)),
        )
    }

    fn ready_attempts(
        &self,
        space: &Space,
        kinds: &[KindAndVersion],
        now: Instant,
        at_most: MaxJobs,
        leaving_out: &[RunId],
    ) -> impl Future<Output = Result<ReadyAttempts, NotRead>> + Send {
        ready(
            self.connection()
                .and_then(|mut connection| {
                    reading::ready(&mut connection, space, kinds, (now, at_most), leaving_out)
                }),
        )
    }

    fn attempt(
        &self,
        space: &Space,
        key: &AttemptKey,
    ) -> impl Future<Output = Result<Option<KeptAttempt>, NotRead>> + Send {
        ready(
            self.connection()
                .and_then(|connection| reading::attempt(&connection, space, key)),
        )
    }

    fn hand_out(
        &self,
        space: &Space,
        hand_out: &HandOut,
    ) -> impl Future<Output = Result<(), NotHandedOut>> + Send {
        ready(
            self.connection()
                .and_then(|mut connection| writing::handed(&mut connection, space, hand_out))
                .unwrap_or_else(|not_read| Err(not_handed_out(not_read))),
        )
    }

    fn beat(
        &self,
        space: &Space,
        key: &AttemptKey,
        at: Instant,
    ) -> impl Future<Output = Result<(), NotBeaten>> + Send {
        ready(
            self.connection()
                .and_then(|mut connection| writing::beaten(&mut connection, space, key, at))
                .unwrap_or_else(|not_read| Err(not_beaten(not_read))),
        )
    }

    fn limits(&self, until: Instant) -> impl Future<Output = Result<Limits, NotRead>> + Send {
        ready(
            self.connection()
                .and_then(|mut connection| reading::limits(&mut connection, until)),
        )
    }
}

/// Returns why a step is not kept, where what it reads was not read as `not_read` says.
const fn not_stepped(not_read: NotRead) -> NotStepped {
    match not_read {
        NotRead::Unavailable => NotStepped::Unavailable,
        NotRead::Unreadable => NotStepped::Unreadable,
    }
}

/// Returns why a settlement is not recorded, where what it reads was not read as `not_read` says.
const fn not_settled(not_read: NotRead) -> NotSettled {
    match not_read {
        NotRead::Unavailable => NotSettled::Unavailable,
        NotRead::Unreadable => NotSettled::Unreadable,
    }
}

/// Returns why a timer's firing is not recorded, where what it reads was not read as `not_read` says.
const fn not_fired(not_read: NotRead) -> NotFired {
    match not_read {
        NotRead::Unavailable => NotFired::Unavailable,
        NotRead::Unreadable => NotFired::Unreadable,
    }
}

/// Returns why an attempt is not handed out, where what it reads was not read as `not_read` says.
const fn not_handed_out(not_read: NotRead) -> NotHandedOut {
    match not_read {
        NotRead::Unavailable => NotHandedOut::Unavailable,
        NotRead::Unreadable => NotHandedOut::Unreadable,
    }
}

/// Returns why a beat is not kept, where what it reads was not read as `not_read` says.
const fn not_beaten(not_read: NotRead) -> NotBeaten {
    match not_read {
        NotRead::Unavailable => NotBeaten::Unavailable,
        NotRead::Unreadable => NotBeaten::Unreadable,
    }
}
