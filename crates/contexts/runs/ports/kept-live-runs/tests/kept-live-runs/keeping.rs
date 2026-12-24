// SPDX-License-Identifier: Apache-2.0
//! An adapter of both ports that keeps in memory, under one lock, and can be told to keep with one fault of this port. It keeps a start and a record through the adapter that `KeptRuns`' tests give its callers, held under that lock, and so passes that port's suite too; beside them it keeps what a runner goes on from, and checks a write's number under the same lock.

mod live;

use std::collections::BTreeMap;
use std::future::{Future, ready};
use std::num::NonZeroU64;
use std::sync::Mutex;

use access::Space;
use at_once::at_once;
use graphs::{Digest, WorkflowName};
use kept_runs::{Keep, KeptParts, KeptRuns, KeptStart, NotKept};
use kinegraph_kept_live_runs::{
    HandOut, NextWrite, NotHandedOut, NotRead, NotSettled, NotStepped, StepWrite, Write,
};
use runs::record::RecordWrite;
use runs::{Attempt, AttemptKey, Instant, Occurrence, RunId, Settled, StartKey, Started, TimerKey};

use crate::records::Keeping as Records;

/// A fault that the adapter keeps with, each against one clause of the port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    /// It answers that it is unavailable, at every call of this port.
    Unavailable,
    /// It answers that what it keeps cannot be read, at every call of this port.
    Unreadable,
    /// It answers that it is unavailable at every write of this port, and reads as it should.
    WritesUnavailable,
    /// It answers a live run that was never started.
    MadeUp,
    /// It leaves the start's `started` out of a run's occurrences.
    NoStart,
    /// It keeps a step's record and drops the attempts that it writes.
    AttemptDropped,
    /// It takes any occurrence that is recorded, whatever was taken before it.
    AnyNumber,
    /// It refuses a write made from a record below the one that it holds, and takes one made from above it.
    BelowOnly,
    /// It keeps the taking and the writes of a step made from another record, and then refuses it.
    MovedButKept,
    /// It answers a step made from a record below the one that it holds as made, and keeps nothing of it, as `KeptRuns::write` answers a late write.
    AsMade,
    /// It numbers a run's settlements and its timers' firings each apart.
    ByKind,
    /// It numbers the occurrences of every run of a space with one counter.
    OneCounter,
    /// It records a settlement of an attempt that has ended.
    SettledTwice,
    /// It records a worker's settlement of an attempt that was never handed out.
    AnySettlement,
    /// It keeps a timer that fired.
    TimerKept,
    /// It orders the ready attempts by their keys alone.
    ByKey,
    /// It answers no next ready instant.
    NoNext,
    /// It gives an attempt as ready before its ready instant.
    Early,
    /// It gives every ready attempt, however few were asked for.
    AnyCount,
    /// It gives a ready attempt of any kind, whatever kinds were asked for.
    AnyKind,
    /// It gives an attempt that was handed out as ready.
    HandedOutReady,
    /// It hands an attempt out whatever record the hand-out was made from.
    FromIgnored,
    /// It hands out an attempt that has ended.
    MarkIgnored,
    /// It keeps the record's write of a hand-out that it refuses as not ready.
    HandOutButKept,
    /// It removes each attempt's key and marks with its text when the run ends.
    KeyDropped,
    /// It leaves a run that a step ended unmarked as ended.
    EndUnmarked,
    /// It answers the engine's settlement of an attempt that the run never had as unknown, though the run has ended.
    UnknownAfterTheEnd,
    /// It answers a worker's settlement of an attempt that was never handed out as ended, where the attempt has ended.
    EndedBeforeUnknown,
    /// It answers a worker's settlement of an attempt that the run never had as ended, where the run has ended.
    EndedFirst,
    /// It reads a run's occurrences by its id alone, whatever its space.
    OneSpace,
    /// It gives the ready attempts of every space.
    AnySpace,
}

/// What it keeps of an attempt.
#[derive(Clone)]
struct Row {
    /// When it was handed out.
    handed_out_at: Option<Instant>,
    /// Whether it ended.
    ended: bool,
    /// Its text, while its run is live.
    attempt: Option<Attempt>,
}

/// What it keeps of a run beside its record, which the records' adapter keeps.
#[derive(Clone)]
struct Run {
    /// Whether a write ended the run.
    ended: bool,
    /// The digest of the revision that the run runs.
    revision: Digest,
    /// The start's `started` with the instant at which it was taken, while the run is live.
    start: Option<(Started, Instant)>,
    /// Each occurrence recorded after the start, by its number.
    occurrences: BTreeMap<u64, (Instant, Occurrence)>,
    /// The last number given to an occurrence, and, with the fault `ByKind`, the last given to a timer's firing.
    given: (u64, u64),
    /// The number of the last occurrence taken.
    taken: u64,
    /// Each attempt, by its key.
    attempts: BTreeMap<AttemptKey, Row>,
    /// Each timer that is set, by its key, with its instant.
    timers: BTreeMap<TimerKey, Instant>,
}

/// What it keeps, under its one lock.
#[derive(Default)]
struct Kept {
    /// Each run's start and record, as the adapter of `KeptRuns`' tests keeps them.
    records: Records,
    /// Each run, by space and id.
    runs: BTreeMap<(Space, RunId), Run>,
    /// The last number given in each space, with the fault `OneCounter`.
    counters: BTreeMap<Space, u64>,
}

/// Where a run's record is kept: the records' adapter, and the run's space and id.
#[derive(Clone, Copy)]
struct Place<'a> {
    /// The records' adapter.
    records: &'a Records,
    /// The run's space.
    space: &'a Space,
    /// The run's id.
    run: &'a RunId,
}

impl Place<'_> {
    /// Returns the number of the run's record, which the records' adapter holds while a row of the run is kept.
    fn number(self) -> NonZeroU64 {
        let none_after = self
            .records
            .parts(self.space, self.run, Some(NonZeroU64::MAX));
        at_once(none_after).unwrap().unwrap().unwrap().number
    }

    /// Writes `write` of the run's record through the records' adapter, by `KeptRuns`' rule.
    fn write(self, write: &RecordWrite) -> Result<(), NotKept> {
        at_once(self.records.write(self.space, self.run, write)).unwrap()
    }
}

/// An adapter of both ports that keeps in memory, with one fault where it is told one.
#[derive(Default)]
pub(crate) struct Keeping {
    /// The fault that it keeps with, where it has one.
    fault: Option<Fault>,
    /// What it keeps.
    kept: Mutex<Kept>,
}

/// Whether a call of the port only reads, or writes.
#[derive(Clone, Copy)]
enum Call {
    /// It only reads.
    Reads,
    /// It writes.
    Writes,
}

/// What an occurrence that is numbered is.
#[derive(Clone, Copy)]
enum Occurred {
    /// An attempt was settled.
    Settled,
    /// A timer fired.
    Fired,
}

/// Whether the store holds the record that a write was made from, as the adapter judges it.
enum Held {
    /// It does.
    Yes,
    /// It does not.
    Moved,
    /// It does not, and answers the call as made, keeping nothing.
    AsMade,
}

impl Keeping {
    /// Returns an empty adapter that keeps with `fault`.
    pub(crate) fn with(fault: Fault) -> Self {
        Self {
            fault: Some(fault),
            kept: Mutex::default(),
        }
    }

    /// Returns whether it keeps with `fault`.
    fn has(&self, fault: Fault) -> bool {
        self.fault == Some(fault)
    }

    /// Returns how `call` of this port is not served, where its fault says so.
    fn unserved(&self, call: Call) -> Option<NotRead> {
        let writes = matches!(call, Call::Writes);
        if self.has(Fault::Unavailable) || (writes && self.has(Fault::WritesUnavailable)) {
            Some(NotRead::Unavailable)
        } else if self.has(Fault::Unreadable) {
            Some(NotRead::Unreadable)
        } else {
            None
        }
    }

    /// Returns whether the record numbered `number` is the one that `write` was made from, as the fault has it.
    fn held(&self, number: NonZeroU64, write: &NextWrite) -> Held {
        let from = write.made_from();
        if from == number || (self.has(Fault::BelowOnly) && from > number) {
            Held::Yes
        } else if self.has(Fault::AsMade) && from < number {
            Held::AsMade
        } else {
            Held::Moved
        }
    }

    /// Returns the next number of an occurrence of `run` of `space`, the run's last plus one, as the fault has it, and notes it.
    fn give(
        &self,
        counters: &mut BTreeMap<Space, u64>,
        space: &Space,
        run: &mut Run,
        occurred: Occurred,
    ) -> NonZeroU64 {
        let last = if self.has(Fault::OneCounter) {
            let counter = counters.entry(space.clone()).or_insert(1);
            *counter += 1;
            *counter
        } else if self.has(Fault::ByKind) && matches!(occurred, Occurred::Fired) {
            run.given.1 = run.given.1.max(1) + 1;
            run.given.1
        } else {
            run.given.0 += 1;
            run.given.0
        };
        NonZeroU64::new(last).unwrap()
    }

    /// Writes `write` of `run`, kept at `place`, by `KeptRuns`' rule, and ends the run where a write that is made ends it, unless the fault leaves it unmarked.
    fn wrote(&self, place: Place<'_>, run: &mut Run, write: &RecordWrite) -> Result<(), NotKept> {
        let made = write.number > place.number();
        place.write(write)?;
        if made && write.ends {
            run.start = None;
            run.ended = !self.has(Fault::EndUnmarked);
        }
        Ok(())
    }

    /// Takes `step`'s occurrence and carries out its writes in `run`.
    fn take(&self, run: &mut Run, step: &StepWrite) {
        run.taken = step.taken().get();
        for write in step.writes() {
            match write {
                Write::Attempt(attempt) => {
                    if !self.has(Fault::AttemptDropped) {
                        let row = Row {
                            handed_out_at: None,
                            ended: false,
                            attempt: Some(Attempt::clone(attempt)),
                        };
                        run.attempts.insert(attempt.key.clone(), row);
                    }
                }
                Write::Timer { key, at } => {
                    run.timers.insert(key.clone(), *at);
                }
            }
        }
    }

    /// Removes what `run` went on from, once a step ended it.
    fn end(&self, run: &mut Run) {
        run.occurrences.clear();
        run.timers.clear();
        if self.has(Fault::KeyDropped) {
            run.attempts.clear();
        }
        for row in run.attempts.values_mut() {
            row.attempt = None;
        }
    }

    /// Makes `step` of `run`, kept at `place`, all of it or none of it.
    fn stepped(&self, place: Place<'_>, run: &mut Run, step: &StepWrite) -> Result<(), NotStepped> {
        if run.ended {
            return Err(NotStepped::Ended);
        }
        let taken = step.taken().get();
        let recorded = (taken == 1 && run.start.is_some()) || run.occurrences.contains_key(&taken);
        let next = self.has(Fault::AnyNumber) || taken == run.taken + 1;
        if !(recorded && next) {
            return Err(NotStepped::NotNext);
        }
        match self.held(place.number(), step.record()) {
            Held::Yes => {}
            Held::AsMade => return Ok(()),
            Held::Moved => {
                if self.has(Fault::MovedButKept) {
                    self.take(run, step);
                }
                return Err(NotStepped::Moved);
            }
        }
        let mut after = run.clone();
        self.take(&mut after, step);
        self.wrote(place, &mut after, step.record().record())
            .map_err(|_| NotStepped::Ended)?;
        if step.record().record().ends {
            self.end(&mut after);
        }
        *run = after;
        Ok(())
    }

    /// Records `settled` of the attempt `key` of `run` at `now`.
    fn settled(
        &self,
        counters: &mut BTreeMap<Space, u64>,
        (space, run): (&Space, &mut Run),
        (key, settled): (&AttemptKey, &Settled),
        now: Instant,
    ) -> Result<NonZeroU64, NotSettled> {
        let row = run.attempts.get(key);
        let worker_s = matches!(settled, Settled::Given(_));
        let never_handed_out = row.is_none_or(|row| row.handed_out_at.is_none());
        let ended_first = (self.has(Fault::EndedFirst) && run.ended)
            || (self.has(Fault::EndedBeforeUnknown) && row.is_some_and(|row| row.ended));
        if worker_s && never_handed_out && !ended_first && !self.has(Fault::AnySettlement) {
            return Err(NotSettled::Unknown);
        }
        if self.has(Fault::UnknownAfterTheEnd) && row.is_none() {
            return Err(NotSettled::Unknown);
        }
        if run.ended {
            return Err(NotSettled::Ended);
        }
        let Some(row) = row else {
            return Err(NotSettled::Unknown);
        };
        if row.ended && !self.has(Fault::SettledTwice) {
            return Err(NotSettled::Ended);
        }
        let number = self.give(counters, space, run, Occurred::Settled);
        let occurrence = Occurrence::AttemptSettled {
            key: key.clone(),
            settlement: settled.clone(),
        };
        run.occurrences.insert(number.get(), (now, occurrence));
        if let Some(row) = run.attempts.get_mut(key) {
            row.ended = true;
        }
        Ok(number)
    }

    /// Hands out `hand_out` of `run`, kept at `place`.
    fn handed(
        &self,
        place: Place<'_>,
        run: &mut Run,
        hand_out: &HandOut,
    ) -> Result<(), NotHandedOut> {
        if run.ended {
            return Err(NotHandedOut::Ended);
        }
        let ready = (run.attempts.get(hand_out.attempt())).is_some_and(|row| {
            (row.handed_out_at.is_none() && !row.ended) || self.has(Fault::MarkIgnored)
        });
        if !ready {
            if self.has(Fault::HandOutButKept) {
                let _kept = self.wrote(place, run, hand_out.record().record());
            }
            return Err(NotHandedOut::NotReady);
        }
        let held = self.held(place.number(), hand_out.record());
        if !self.has(Fault::FromIgnored) && !matches!(held, Held::Yes) {
            return Err(NotHandedOut::Moved);
        }
        if let Some(row) = run.attempts.get_mut(hand_out.attempt()) {
            row.handed_out_at = Some(hand_out.at());
        }
        self.wrote(place, run, hand_out.record().record())
            .map_err(|_| NotHandedOut::Ended)
    }
}

impl Kept {
    /// Returns the run `run` of `space`; with the fault `OneSpace`, the first of that id in any space.
    fn run(&self, space: &Space, run: &RunId, fault: Option<Fault>) -> Option<&Run> {
        if fault == Some(Fault::OneSpace) {
            (self.runs.iter())
                .find(|((_, id), _)| id == run)
                .map(|(_, kept)| kept)
        } else {
            self.runs.get(&(space.clone(), run.clone()))
        }
    }
}

impl KeptRuns for Keeping {
    fn named(
        &self,
        space: &Space,
        workflow: &WorkflowName,
        key: &StartKey,
    ) -> impl Future<Output = Result<Option<RunId>, kept_runs::NotRead>> + Send {
        let kept = self.kept.lock().unwrap();
        ready(at_once(kept.records.named(space, workflow, key)).unwrap())
    }

    fn start(
        &self,
        space: &Space,
        start: &KeptStart,
    ) -> impl Future<Output = Result<Keep, NotKept>> + Send {
        let mut kept = self.kept.lock().unwrap();
        let answer = at_once(kept.records.start(space, start)).unwrap();
        if matches!(answer, Ok(Keep::Kept)) {
            let run = Run {
                ended: false,
                revision: start.revision.clone(),
                start: Some((start.started.clone(), start.at)),
                occurrences: BTreeMap::new(),
                given: (1, 1),
                taken: 0,
                attempts: BTreeMap::new(),
                timers: BTreeMap::new(),
            };
            kept.runs
                .insert((space.clone(), start.started.run.clone()), run);
        }
        ready(answer)
    }

    fn parts(
        &self,
        space: &Space,
        run: &RunId,
        after: Option<NonZeroU64>,
    ) -> impl Future<Output = Result<Option<KeptParts>, kept_runs::NotRead>> + Send {
        let kept = self.kept.lock().unwrap();
        ready(at_once(kept.records.parts(space, run, after)).unwrap())
    }

    fn write(
        &self,
        space: &Space,
        run: &RunId,
        write: &RecordWrite,
    ) -> impl Future<Output = Result<(), NotKept>> + Send {
        let mut kept = self.kept.lock().unwrap();
        let Kept { records, runs, .. } = &mut *kept;
        let place = Place {
            records,
            space,
            run,
        };
        let answer = match runs.get_mut(&(space.clone(), run.clone())) {
            None => place.write(write),
            Some(row) => self.wrote(place, row, write),
        };
        ready(answer)
    }
}
