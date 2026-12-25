// SPDX-License-Identifier: Apache-2.0
//! The writes that a live run's step and hand-out carry into the store: the record's, which is the next after the record that it was made from and names its run, and each command's.
//!
//! What makes a write the next, and of which run, is checked here, once, where it is made. An adapter reads a [`NextWrite`], a [`StepWrite`] and a [`HandOut`] and cannot make one, so it never holds the check again; it holds only that the store still keeps the record that the write was made from.

use std::num::NonZeroU64;

use std::num::NonZeroU32;

use machine::{attempt_key, finish_key, job_key, record_handed_out};
use runs::record::{Firing, Open, Record, RecordWrite, Status, Worker};
use runs::{Attempt, AttemptKey, Command, Ended, Instant, JobKey, RunId, TimerKey};

use crate::FirstLimit;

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

/// One step of a live run, as the store keeps it (local §3): the occurrence that it takes, what each of its commands writes, and the record's write, which names the run. Each attempt and each timer that it writes is open in the record after it, as it writes it, and each that the record after it holds open and the record before it did not is one that it writes: the writes are the step's. Its record's write ends the run exactly where it asks `finish`, alone, with the run's own key and the ending that the record holds.
#[derive(Clone, Debug, PartialEq)]
pub struct StepWrite {
    /// The number of the occurrence that the step takes.
    taken: NonZeroU64,
    /// What each of the step's commands writes, in the order of the commands (machine §6).
    writes: Vec<Write>,
    /// The record's write. Where it ends the run, the step asked `finish` alone, and writes nothing else.
    record: NextWrite,
}

impl StepWrite {
    /// Returns the step that takes the occurrence numbered `taken`, asks for `commands`, and writes `after`, the record after it, as the next after `before` ([`NextWrite::after`]); it writes, in the order of the commands, an open attempt for each `run` and a timer for each `set_timer`, and nothing for `finish`, whose ending the record's write is.
    ///
    /// None where the record's write is not the next; where it ends the run and the step does not ask `finish` alone, or asks `finish` and it does not end the run; where `finish`'s key is not the one of the record's run (machine §4), or its ending is not the one that `after` holds: its status, and its output or its error; where a `run`'s attempt is not open in `after` as the command asks for it: its job's key and its own are not those made again from the record's run, its firing and its number (machine §4), its job is not open, or is handed out, or its firing's newest attempt in `after` is not of its number, is not ready from its `not_before` (record §2.3), or has been handed out or has ended; where `after` holds no timer open of a `set_timer`'s key and instant; or where `after` holds open an attempt or a timer that `before` did not hold open and no command writes.
    #[must_use]
    pub fn new(
        taken: NonZeroU64,
        commands: &[Command],
        before: &Record,
        after: &Record,
    ) -> Option<Self> {
        let record = NextWrite::after(before, after)?;
        let mut writes = Vec::new();
        for command in commands {
            match command {
                Command::Run(attempt) => {
                    if !open_as_asked(attempt, record.run(), after) {
                        return None;
                    }
                    writes.push(Write::Attempt(Box::new(attempt.clone())));
                }
                Command::SetTimer { key, at } => {
                    if !timers(after).any(|(open, due)| open == key && due == *at) {
                        return None;
                    }
                    let (key, at) = (key.clone(), *at);
                    writes.push(Write::Timer { key, at });
                }
                // `finish` writes nothing: the record's write is the run's end.
                Command::Finish { key, ended } => {
                    if !(*key == finish_key(record.run()) && ends_as(ended, &after.run.status)) {
                        return None;
                    }
                }
            }
        }
        let finish = (commands.iter()).any(|command| match command {
            Command::Finish { key: _, ended: _ } => true,
            Command::Run(_) | Command::SetTimer { key: _, at: _ } => false,
        });
        // A `finish` beside a record that does not end the run is refused above, since no ending is a status of a live run.
        let alone = !record.record.ends || (finish && commands.len() == 1);
        (alone && opened_by(&writes, before, after)).then_some(Self {
            taken,
            writes,
            record,
        })
    }

    /// Returns the step as it is, taking the occurrence numbered `taken` in place of its own. It is the walk's and the suite's of this crate alone: the suite hands an adapter a step that does not take the next occurrence, to hold it to [`NotStepped::NotNext`](crate::NotStepped::NotNext).
    #[must_use]
    pub(crate) fn taking(&self, taken: NonZeroU64) -> Self {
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

/// What a step writes for a command (local §3), as this build has the commands: `run` and `set_timer`. The third, `finish`, is the record's write that ends the run, which a step asks alone, and writes nothing else.
#[derive(Clone, Debug, PartialEq)]
pub enum Write {
    /// `run`: the attempt, open, for a worker to be handed. It may be handed out from its `not_before`, which is the record's `ready_at` for it (record §2.3), as [`StepWrite::new`] holds. It is boxed, since an attempt's text is many times the size of a timer.
    Attempt(Box<Attempt>),
    /// `set_timer`: the timer, with its instant.
    Timer {
        /// The timer's key.
        key: TimerKey,
        /// The instant at which it fires.
        at: Instant,
    },
}

/// Whether `ended`, the ending that a step's `finish` asks for, is the one of `status`, the run's status in the record after the step: its status, with the output or the error that it holds.
fn ends_as(ended: &Ended, status: &Status) -> bool {
    match (ended, status) {
        (
            Ended::Completed { output },
            Status::Completed {
                output: written,
                ended_at: _,
            },
        ) => output == written,
        (
            Ended::Failed { error },
            Status::Failed {
                error: written,
                ended_at: _,
            },
        ) => error == written,
        (Ended::Cancelled, Status::Cancelled { ended_at: _ }) => true,
        (Ended::Completed { output: _ } | Ended::Failed { error: _ } | Ended::Cancelled, _) => {
            false
        }
    }
}

/// Whether `attempt`, which a step of the run `run` asks for, is open in `after` as it is asked for: its keys are those of `run`, its job is open and its entry in `open` does not say that it is handed out, and its firing's attempt that waits ([`Firing::waiting`]) is of its number and ready from its `not_before`. The entry and the firing are each read, so that a record in which they disagree, either way, is refused.
fn open_as_asked(attempt: &Attempt, run: &RunId, after: &Record) -> bool {
    let job = job_key(run, &attempt.node, &attempt.tag);
    let keys = attempt.job == job && attempt.key == attempt_key(&job, attempt.attempt);
    let job_open = jobs(after).any(|(key, handed_out, _)| *key == job && !handed_out);
    let waiting = (after.firing(&attempt.node, &attempt.tag)).and_then(Firing::waiting);
    keys && job_open
        && waiting.is_some_and(|waiting| {
            waiting.attempt == attempt.attempt && waiting.ready_at == attempt.not_before
        })
}

/// Whether each attempt and each timer that `after` holds open and `before` did not is one that `writes` writes: a job open in `after` whose firing's newest attempt is not the one of that job open in `before`, and a timer open in `after` whose key `before` did not hold open.
fn opened_by(writes: &[Write], before: &Record, after: &Record) -> bool {
    let attempts = jobs(after)
        .filter(|&(key, _, newest)| {
            !jobs(before).any(|(was, _, then)| was == key && then == newest)
        })
        .all(|(key, _, newest)| {
            (writes.iter()).any(|write| match write {
                Write::Attempt(attempt) => attempt.job == *key && Some(attempt.attempt) == newest,
                Write::Timer { key: _, at: _ } => false,
            })
        });
    let set = timers(after)
        .filter(|&(key, _)| !timers(before).any(|(was, _)| was == key))
        .all(|(key, at)| {
            (writes.iter()).any(|write| match write {
                Write::Attempt(_) => false,
                Write::Timer {
                    key: written,
                    at: due,
                } => written == key && *due == at,
            })
        });
    attempts && set
}

/// Returns each job that `record` holds open: its key, whether it is handed out, and the number of its firing's newest attempt, where the record holds one.
fn jobs(record: &Record) -> impl Iterator<Item = (&JobKey, bool, Option<NonZeroU32>)> {
    (record.run.open.iter()).filter_map(|open| match open {
        Open::Job {
            node,
            tag,
            key,
            kind: _,
            handed_out,
        } => {
            let newest =
                (record.firing(node, tag).and_then(Firing::newest)).map(|newest| newest.attempt);
            Some((key, *handed_out, newest))
        }
        Open::Timer {
            node: _,
            tag: _,
            key: _,
            name: _,
            at: _,
        } => None,
    })
}

/// Returns each timer that `record` holds open: its key and its instant.
fn timers(record: &Record) -> impl Iterator<Item = (&TimerKey, Instant)> {
    (record.run.open.iter()).filter_map(|open| match open {
        Open::Job {
            node: _,
            tag: _,
            key: _,
            kind: _,
            handed_out: _,
        } => None,
        Open::Timer {
            node: _,
            tag: _,
            key,
            name: _,
            at,
        } => Some((key, *at)),
    })
}

/// One attempt handed out (local §4), with its first limit from then on and the write of the record after it, which names the worker that it was handed out to, where it was handed out to one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandOut {
    /// The attempt's key.
    attempt: AttemptKey,
    /// The instant at which it is handed out.
    at: Instant,
    /// The limit that it passes first from its hand-out on.
    first_limit: FirstLimit,
    /// The record's write after it.
    record: NextWrite,
}

impl HandOut {
    /// Returns the hand-out of `attempt`, as the step that asked for it wrote it, of the run whose record is `before`, at `at`, to `worker` where one is handed it, with its first limit from then on, as [`FirstLimit::handed_out`] gives it, and the record after it, as the machine's `record_handed_out` makes it (record §2.3); none where that record does not change, or ends the run. The machine gives the record as it stood where the attempt cannot be handed out: it is not the newest attempt of a job that is open, it has ended, it is handed out already, or it is not yet ready (worker §4). So the attempt, the instant, the limit and the write are one hand-out, of one attempt; the worker is in the write alone.
    #[must_use]
    pub fn new(
        before: &Record,
        attempt: &Attempt,
        worker: Option<&Worker>,
        at: Instant,
    ) -> Option<(Self, Record)> {
        let after = record_handed_out(before, &attempt.key, worker, at);
        let record = NextWrite::after(before, &after)?;
        let changes = record.record.number != record.from;
        (changes && !record.record.ends).then(|| {
            let hand_out = Self {
                attempt: attempt.key.clone(),
                at,
                first_limit: FirstLimit::handed_out(worker, at, attempt.timeout_seconds),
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

    /// Returns the limit that the attempt passes first from its hand-out on.
    #[must_use]
    pub const fn first_limit(&self) -> FirstLimit {
        self.first_limit
    }

    /// Returns the record's write after it, which names the run.
    #[must_use]
    pub const fn record(&self) -> &NextWrite {
        &self.record
    }
}
