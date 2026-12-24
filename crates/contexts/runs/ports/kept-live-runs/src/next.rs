// SPDX-License-Identifier: Apache-2.0
//! The writes that a live run's step and hand-out carry into the store: the record's, which is the next after the record that it was made from and names its run, and each command's.
//!
//! What makes a write the next, and of which run, is checked here, once, where it is made. An adapter reads a [`NextWrite`], a [`StepWrite`] and a [`HandOut`] and cannot make one, so it never holds the check again; it holds only that the store still keeps the record that the write was made from.

use std::num::NonZeroU64;

use machine::{attempt_key, job_key, record_handed_out};
use runs::record::{Record, RecordWrite, Worker};
use runs::{Attempt, AttemptKey, Instant, RunId, TimerKey};

/// A write of a live run's record that is the next after the record that it was made from (record §1, §7): it names the run of both records; its number is the record's and it holds no part, or its number is the record's plus one and it holds a part, and every part that it holds was changed at that number; and a write that ends the run holds a part, since a run's end changes its own fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NextWrite {
    /// The run whose record it is.
    run: RunId,
    /// The number of the record that the write was made from.
    from: NonZeroU64,
    /// The write.
    record: RecordWrite,
}

impl NextWrite {
    /// Returns the write of `after` that is the next after `before`, the record that it was made from: each part of `after` changed after `before`'s number, as [`RecordWrite::of`] makes it; none where the two are records of two runs, or the write is not the next.
    #[must_use]
    pub fn after(before: &Record, after: &Record) -> Option<Self> {
        let from = before.number;
        let record = RecordWrite::of(after, Some(from));
        let unchanged = record.number == from && record.parts.is_empty();
        let next = from.checked_add(1).is_some_and(|next| {
            record.number == next
                && !record.parts.is_empty()
                && (record.parts.iter()).all(|part| part.changed == next)
        });
        let ends_whole = !record.ends || !record.parts.is_empty();
        let one_run = before.run.run == after.run.run;
        (one_run && (unchanged || next) && ends_whole).then(|| Self {
            run: after.run.run.clone(),
            from,
            record,
        })
    }

    /// Returns the run whose record it is.
    #[must_use]
    pub const fn run(&self) -> &RunId {
        &self.run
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

/// One step of a live run, as the store keeps it (local §3): the occurrence that it takes, what each of its commands writes, and the record's write, which names the run; each attempt that it writes is of that run.
#[derive(Clone, Debug, PartialEq)]
pub struct StepWrite {
    /// The number of the occurrence that the step takes.
    taken: NonZeroU64,
    /// What each of the step's commands writes, in the order of the commands (machine §6).
    writes: Vec<Write>,
    /// The record's write. Where it ends the run, it is the command `finish`, which writes nothing else.
    record: NextWrite,
}

impl StepWrite {
    /// Returns the step that takes the occurrence numbered `taken`, writes `writes` in their order, and writes the record by `record`; none where an attempt among `writes` is of another run than the record's, as its keys say when they are made again from the record's run, the attempt's firing and its number (machine §4). A timer's write holds its key alone, of which nothing is read, so a timer is not judged so.
    #[must_use]
    pub fn new(taken: NonZeroU64, writes: Vec<Write>, record: NextWrite) -> Option<Self> {
        let of_the_run = (writes.iter()).all(|write| match write {
            Write::Attempt(attempt) => {
                let job = job_key(record.run(), &attempt.node, &attempt.tag);
                attempt.key == attempt_key(&job, attempt.attempt) && attempt.job == job
            }
            Write::Timer { key: _, at: _ } => true,
        });
        of_the_run.then_some(Self {
            taken,
            writes,
            record,
        })
    }

    /// Returns the step as it is, taking the occurrence numbered `taken` in place of its own.
    #[must_use]
    pub fn taking(&self, taken: NonZeroU64) -> Self {
        Self {
            taken,
            ..self.clone()
        }
    }

    /// Returns the number of the occurrence that the step takes.
    #[must_use]
    pub const fn taken(&self) -> NonZeroU64 {
        self.taken
    }

    /// Returns what each of the step's commands writes, in their order.
    #[must_use]
    pub fn writes(&self) -> &[Write] {
        &self.writes
    }

    /// Returns the record's write, which names the run.
    #[must_use]
    pub const fn record(&self) -> &NextWrite {
        &self.record
    }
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
    /// Returns the hand-out of the attempt `attempt` of the run whose record is `before`, at `at`, to `worker` where one is handed it, with the record after it, as the machine's `record_handed_out` makes it (record §2.3); none where that record does not change, or ends the run. The machine gives the record as it stood where the attempt cannot be handed out: it is not the newest attempt of a job that is open, it has ended, it is handed out already, or it is not yet ready (worker §4). So the attempt, the instant and the write are one hand-out, of one attempt.
    #[must_use]
    pub fn new(
        before: &Record,
        attempt: AttemptKey,
        worker: Option<&Worker>,
        at: Instant,
    ) -> Option<(Self, Record)> {
        let after = record_handed_out(before, &attempt, worker, at);
        let record = NextWrite::after(before, &after)?;
        let changes = record.record.number != record.from;
        (changes && !record.record.ends).then(|| {
            let hand_out = Self {
                attempt,
                at,
                record,
            };
            (hand_out, after)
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

    /// Returns the record's write after it, which names the run.
    #[must_use]
    pub const fn record(&self) -> &NextWrite {
        &self.record
    }
}
