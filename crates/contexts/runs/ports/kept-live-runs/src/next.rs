// SPDX-License-Identifier: Apache-2.0
//! The writes that a live run's step and hand-out carry into the store: the record's, which is the next after the record that it was made from and names its run, and each command's.
//!
//! What makes a write the next, and of which run, is checked once, where a [`NextWrite`] is made; what makes a step's writes the step's, and a hand-out's its attempt's, is checked here, once, where each is made. An adapter reads a [`NextWrite`], a [`StepWrite`] and a [`HandOut`] and cannot make one, so it never holds the check again; it holds only that the store still keeps the record that the write was made from.

use std::num::NonZeroU64;

use std::num::NonZeroU32;

use check::Graph;
use kept_runs::NextWrite;
use machine::{attempt_key, finish_key, is_mounted, job_key, record_handed_out};
use runs::record::{Firing, Open, Record, Status, Worker};
use runs::{
    Attempt, AttemptKey, Command, Ended, Instant, JobKey, Made, Occurrence, RunId, Settled,
    TimerKey,
};

use crate::FirstLimit;

/// One step of a live run, as the store keeps it (local §3): the occurrence that it takes, what each of its commands writes, and the record's write, which names the run. Each attempt and each timer that it writes is open in the record after it, as it writes it, and each that the record after it holds open and the record before it did not is one that it writes: the writes are the step's. Of an attempt at the work of a mounted process it writes the settlement instead ([`StepWrite::with_no_runner`]). Its record's write ends the run exactly where it asks `finish`, and writes nothing beside it, with the run's own key and the ending that the record holds.
#[derive(Clone, Debug, PartialEq)]
pub struct StepWrite {
    /// The number of the occurrence that the step takes.
    taken: NonZeroU64,
    /// What each of the step's commands writes, in the order of the commands (machine §6).
    writes: Vec<Write>,
    /// The record's write. Where it ends the run, the step asked `finish`, and writes nothing else.
    record: NextWrite,
}

impl StepWrite {
    /// Returns the step that takes the occurrence numbered `taken`, asks for `commands`, and writes `after`, the record after it, as the next after `before` ([`NextWrite::after`]); it writes, in the order of the commands, an open attempt for each `run` and a timer for each `set_timer`; nothing for `finish`, whose ending the record's write is; and nothing for `cancel`, which the machine asks for the work of a mounted process alone, of whose attempt the store keeps nothing.
    ///
    /// None where the record's write is not the next; where it ends the run and the step does not ask `finish` once, or writes anything beside it, or asks `finish` and it does not end the run; where `finish`'s key is not the one of the record's run (machine §4), or its ending is not the one that `after` holds: its status, and its output or its error; where a `run`'s attempt is not open in `after` as the command asks for it: its job's key and its own are not those made again from the record's run, its firing and its number (machine §4), its job is not open, or is handed out, or its firing's newest attempt in `after` is not of its number, is not ready from its `not_before` (record §2.3), or has been handed out or has ended; where `after` holds no timer open of a `set_timer`'s key and instant, or holds open the job that a `cancel` names; or where `after` holds open an attempt or a timer that `before` did not hold open and no command writes.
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
                // `cancel` writes nothing: the store keeps nothing of an attempt at the work of a mounted process.
                Command::Cancel { key } => {
                    if jobs(after).any(|(open, _, _)| open == key) {
                        return None;
                    }
                }
                // `finish` writes nothing: the record's write is the run's end.
                Command::Finish { key, ended } => {
                    if !(*key == finish_key(record.run()) && ends_as(ended, &after.run.status)) {
                        return None;
                    }
                }
            }
        }
        let finishes = (commands.iter())
            .filter(|command| match command {
                Command::Finish { key: _, ended: _ } => true,
                Command::Run(_)
                | Command::Cancel { key: _ }
                | Command::SetTimer { key: _, at: _ } => false,
            })
            .count();
        // A `finish` beside a record that does not end the run is refused above, since no ending is a status of a live run.
        let alone = !record.record().ends || (finishes == 1 && writes.is_empty());
        (alone && opened_by(&writes, before, after)).then_some(Self {
            taken,
            writes,
            record,
        })
    }

    /// Returns the step, of a run of `graph`, with the settlement of each attempt that it asks for at the work of a mounted process written in place of the attempt (local §3): as failed with `attempt.no_runner`, at `at`, the instant at which the runner makes the step, since no kind is mounted under the local runner (manifest §1). Every other write is as it was, and so is the record's: the settlement is an occurrence of the run, which a later step takes.
    #[must_use]
    pub fn with_no_runner(self, graph: &Graph, at: Instant) -> Self {
        let writes = (self.writes.into_iter())
            .map(|write| match write {
                Write::Attempt(attempt) if is_mounted(graph, &attempt) => {
                    Write::NoRunner(NoRunner {
                        attempt: attempt.key,
                        at,
                    })
                }
                Write::Attempt(_) | Write::NoRunner(_) | Write::Timer { key: _, at: _ } => write,
            })
            .collect();
        Self { writes, ..self }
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

/// What a step writes for a command (local §3), as this build has the commands: for `run`, one of two cases, and for `set_timer`. For `cancel` it writes nothing, as [`StepWrite::new`] says, and `finish` is the record's write that ends the run, beside which a step writes nothing else.
#[derive(Clone, Debug, PartialEq)]
pub enum Write {
    /// `run`: the attempt, open, for a worker to be handed. It may be handed out from its `not_before`, which is the record's `ready_at` for it (record §2.3), as [`StepWrite::new`] holds. It is boxed, since an attempt's text is many times the size of a timer.
    Attempt(Box<Attempt>),
    /// `run`, for the work of a mounted process: that its attempt settles as failed, since nothing here runs it.
    NoRunner(NoRunner),
    /// `set_timer`: the timer, with its instant.
    Timer {
        /// The timer's key.
        key: TimerKey,
        /// The instant at which it fires.
        at: Instant,
    },
}

/// That an attempt at the work of a mounted process settles as failed with `attempt.no_runner`, by the engine, at an instant (local §3, errors §3.1): the attempt's key and that instant, and no settlement, since it is always the one that [`NoRunner::occurrence`] gives. [`StepWrite::with_no_runner`] alone makes one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoRunner {
    /// The attempt's key.
    attempt: AttemptKey,
    /// The instant at which it settles.
    at: Instant,
}

impl NoRunner {
    /// Returns the instant at which the attempt settles, at which its occurrence is recorded.
    #[must_use]
    pub const fn at(&self) -> Instant {
        self.at
    }

    /// Returns the occurrence that the step records for it, as the run's next: the attempt settled as failed with `attempt.no_runner`, a failure that the engine made ([`Made::no_runner`]).
    #[must_use]
    pub fn occurrence(&self) -> Occurrence {
        Occurrence::AttemptSettled {
            key: self.attempt.clone(),
            settlement: Settled::Made(Made::no_runner()),
        }
    }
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
                Write::NoRunner(_) | Write::Timer { key: _, at: _ } => false,
            })
        });
    let set = timers(after)
        .filter(|&(key, _)| !timers(before).any(|(was, _)| was == key))
        .all(|(key, at)| {
            (writes.iter()).any(|write| match write {
                Write::Attempt(_) | Write::NoRunner(_) => false,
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
        let changes = record.record().number != record.made_from();
        (changes && !record.record().ends).then(|| {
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
