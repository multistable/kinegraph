// SPDX-License-Identifier: Apache-2.0
//! The writes that a live run's step and hand-out carry into the store: the record's, which is the next after the record that it was made from, and each command's.
//!
//! What makes a write the next is checked here, once, where it is made. An adapter reads a [`NextWrite`] and a [`HandOut`] and cannot make one, so it never holds the check again; it holds only that the store still keeps the record that the write was made from.

use std::num::NonZeroU64;

use runs::record::RecordWrite;
use runs::{Attempt, AttemptKey, Instant, TimerKey};

/// A write of a live run's record that is the next after the record numbered `from` (record §1, §7): its number is `from` and it holds no part, or its number is `from + 1` and every part that it holds was changed at that number; and a write that ends the run holds a part, since a run's end changes its own fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NextWrite {
    /// The number of the record that the write was made from.
    from: NonZeroU64,
    /// The write.
    record: RecordWrite,
}

impl NextWrite {
    /// Returns the write `record`, made from the record numbered `from`, where it is the next after it; none where it is not.
    #[must_use]
    pub fn after(from: NonZeroU64, record: RecordWrite) -> Option<Self> {
        let unchanged = record.number == from && record.parts.is_empty();
        let next = from.checked_add(1).is_some_and(|next| {
            record.number == next && (record.parts.iter()).all(|part| part.changed == next)
        });
        let ends_whole = !record.ends || !record.parts.is_empty();
        ((unchanged || next) && ends_whole).then_some(Self { from, record })
    }

    /// Returns the number of the record that the write was made from.
    #[must_use]
    pub const fn made_from(&self) -> NonZeroU64 {
        self.from
    }

    /// Returns the write.
    #[must_use]
    pub const fn record(&self) -> &RecordWrite {
        &self.record
    }
}

/// One step of a live run, as the store keeps it (local §3).
#[derive(Clone, Debug, PartialEq)]
pub struct StepWrite {
    /// The number of the occurrence that the step takes.
    pub taken: NonZeroU64,
    /// What each of the step's commands writes, in the order of the commands (machine §6).
    pub writes: Vec<Write>,
    /// The record's write. Where it ends the run, it is the command `finish`, which writes nothing else.
    pub record: NextWrite,
}

/// What a step writes for a command (local §3), as this build has the commands: `run` and `set_timer`. The third, `finish`, is the record's write that ends the run.
#[derive(Clone, Debug, PartialEq)]
pub enum Write {
    /// `run`: the attempt, open, for a worker to be handed. It may be handed out from its `not_before`, which is the record's `ready_at` for it (record §2.3). It is boxed, since an attempt's text is many times the size of a timer.
    Attempt(Box<Attempt>),
    /// `set_timer`: the timer, with its instant.
    Timer {
        /// The timer's key.
        key: TimerKey,
        /// The instant at which it fires.
        at: Instant,
    },
}

/// One attempt handed out (local §4), with the write of the record after it, which names the worker that it was handed out to, where it was handed out to one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandOut {
    /// The attempt's key.
    attempt: AttemptKey,
    /// The instant at which it is handed out.
    at: Instant,
    /// The record's write after it.
    record: NextWrite,
}

impl HandOut {
    /// Returns the hand-out of the attempt `attempt` at `at`, whose record's write is `record`, where that write changes the record and does not end the run; none otherwise. The machine's `record_handed_out` gives the record as it stood where the attempt cannot be handed out: it is not the newest attempt of a job that is open, it has ended, it is handed out already, or it is not yet ready. A write that changes nothing is so no hand-out, and a hand-out ends no run.
    #[must_use]
    pub fn new(attempt: AttemptKey, at: Instant, record: NextWrite) -> Option<Self> {
        let changes = record.record.number != record.from;
        (changes && !record.record.ends).then_some(Self {
            attempt,
            at,
            record,
        })
    }

    /// Returns the key of the attempt that is handed out.
    #[must_use]
    pub const fn attempt(&self) -> &AttemptKey {
        &self.attempt
    }

    /// Returns the instant at which it is handed out.
    #[must_use]
    pub const fn at(&self) -> Instant {
        self.at
    }

    /// Returns the record's write after it.
    #[must_use]
    pub const fn record(&self) -> &NextWrite {
        &self.record
    }
}
