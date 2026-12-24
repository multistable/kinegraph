// SPDX-License-Identifier: Apache-2.0
//! An adapter of both ports that keeps in memory, under one lock, and can be told to keep with one fault of this port. It keeps a start and a record by `KeptRuns`' rule in its own words, and so passes that port's suite too; beside them it keeps what a runner goes on from, and checks a write's number under the lock that holds this port's rows.

mod live;

use std::collections::BTreeMap;
use std::future::{Future, ready};
use std::num::NonZeroU64;
use std::sync::Mutex;

use access::Space;
use graphs::{Digest, WorkflowName};
use kept_runs::{Keep, KeptParts, KeptRuns, KeptStart, NotKept};
use kinegraph_kept_live_runs::{
    HandOut, NextWrite, NotHandedOut, NotRead, NotSettled, NotStepped, StepWrite, Write,
};
use runs::record::{PartText, RecordWrite};
use runs::{Attempt, AttemptKey, Instant, Occurrence, RunId, Settled, StartKey, Started, TimerKey};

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
    /// It answers a settlement of an attempt that the run never had as unknown, though the run has ended.
    UnknownAfterTheEnd,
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

/// What it keeps of a run.
#[derive(Clone)]
struct Run {
    /// The record's number.
    number: NonZeroU64,
    /// Each part, by its kind and its name.
    parts: BTreeMap<(String, String), PartText>,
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
    /// The run that each key names, by space, workflow and key.
    keys: BTreeMap<(Space, WorkflowName, StartKey), RunId>,
    /// Each run, by space and id.
    runs: BTreeMap<(Space, RunId), Run>,
    /// The last number given in each space, with the fault `OneCounter`.
    counters: BTreeMap<Space, u64>,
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

    /// Returns whether `run` holds the record that `write` was made from, as the fault has it.
    fn held(&self, run: &Run, write: &NextWrite) -> Held {
        let (from, number) = (write.made_from(), run.number);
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

    /// Writes `write` of `run` by `KeptRuns`' rule, and ends the run where the write ends it, unless the fault leaves it unmarked.
    fn wrote(&self, run: &mut Run, write: &RecordWrite) -> Result<(), NotKept> {
        if write.number <= run.number {
            return Ok(());
        }
        if run.ended {
            return Err(NotKept::Ended);
        }
        for part in &write.parts {
            let key = (part.kind.as_str().to_owned(), part.name.clone());
            let newer = (run.parts.get(&key)).is_none_or(|held| part.changed > held.changed);
            if newer {
                run.parts.insert(key, part.clone());
            }
        }
        run.number = write.number;
        if write.ends {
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

    /// Makes `step` of `run`, all of it or none of it.
    fn stepped(&self, run: &mut Run, step: &StepWrite) -> Result<(), NotStepped> {
        if run.ended {
            return Err(NotStepped::Ended);
        }
        let taken = step.taken().get();
        let recorded = (taken == 1 && run.start.is_some()) || run.occurrences.contains_key(&taken);
        let next = self.has(Fault::AnyNumber) || taken == run.taken + 1;
        if !(recorded && next) {
            return Err(NotStepped::NotNext);
        }
        match self.held(run, step.record()) {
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
        self.wrote(&mut after, step.record().record())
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
        if self.has(Fault::UnknownAfterTheEnd) && !run.attempts.contains_key(key) {
            return Err(NotSettled::Unknown);
        }
        if run.ended {
            return Err(NotSettled::Ended);
        }
        let Some(row) = run.attempts.get(key) else {
            return Err(NotSettled::Unknown);
        };
        let given = matches!(settled, Settled::Given(_));
        if given && row.handed_out_at.is_none() && !self.has(Fault::AnySettlement) {
            return Err(NotSettled::Unknown);
        }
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

    /// Hands out `hand_out` of `run`.
    fn handed(&self, run: &mut Run, hand_out: &HandOut) -> Result<(), NotHandedOut> {
        if run.ended {
            return Err(NotHandedOut::Ended);
        }
        let ready = (run.attempts.get(hand_out.attempt())).is_some_and(|row| {
            (row.handed_out_at.is_none() && !row.ended) || self.has(Fault::MarkIgnored)
        });
        if !ready {
            if self.has(Fault::HandOutButKept) {
                let _kept = self.wrote(run, hand_out.record().record());
            }
            return Err(NotHandedOut::NotReady);
        }
        if !self.has(Fault::FromIgnored) && !matches!(self.held(run, hand_out.record()), Held::Yes)
        {
            return Err(NotHandedOut::Moved);
        }
        if let Some(row) = run.attempts.get_mut(hand_out.attempt()) {
            row.handed_out_at = Some(hand_out.at());
        }
        self.wrote(run, hand_out.record().record())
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
        let named = (kept
            .keys
            .get(&(space.clone(), workflow.clone(), key.clone())))
        .cloned();
        ready(Ok(named))
    }

    fn start(
        &self,
        space: &Space,
        start: &KeptStart,
    ) -> impl Future<Output = Result<Keep, NotKept>> + Send {
        let mut kept = self.kept.lock().unwrap();
        let id = (space.clone(), start.started.run.clone());
        if kept.runs.contains_key(&id) {
            return ready(Err(NotKept::Unavailable));
        }
        let key = (start.key.clone()).map(|key| (space.clone(), start.workflow.clone(), key));
        if let Some(named) = key.as_ref().and_then(|key| kept.keys.get(key)) {
            return ready(Ok(Keep::Named(named.clone())));
        }
        let parts = (start.record.parts.iter())
            .map(|part| {
                (
                    (part.kind.as_str().to_owned(), part.name.clone()),
                    part.clone(),
                )
            })
            .collect();
        let run = Run {
            number: start.record.number,
            parts,
            ended: false,
            revision: start.revision.clone(),
            start: Some((start.started.clone(), start.at)),
            occurrences: BTreeMap::new(),
            given: (1, 1),
            taken: 0,
            attempts: BTreeMap::new(),
            timers: BTreeMap::new(),
        };
        if let Some(key) = key {
            kept.keys.insert(key, start.started.run.clone());
        }
        kept.runs.insert(id, run);
        ready(Ok(Keep::Kept))
    }

    fn parts(
        &self,
        space: &Space,
        run: &RunId,
        after: Option<NonZeroU64>,
    ) -> impl Future<Output = Result<Option<KeptParts>, kept_runs::NotRead>> + Send {
        let kept = self.kept.lock().unwrap();
        let parts = kept.runs.get(&(space.clone(), run.clone())).map(|run| {
            let mut parts: Vec<PartText> = (run.parts.values())
                .filter(|part| after.is_none_or(|after| part.changed > after))
                .cloned()
                .collect();
            parts.sort_by(|one, other| {
                (one.kind.as_str(), &one.place, &one.name).cmp(&(
                    other.kind.as_str(),
                    &other.place,
                    &other.name,
                ))
            });
            KeptParts {
                number: run.number,
                parts,
            }
        });
        ready(Ok(parts))
    }

    fn write(
        &self,
        space: &Space,
        run: &RunId,
        write: &RecordWrite,
    ) -> impl Future<Output = Result<(), NotKept>> + Send {
        let mut kept = self.kept.lock().unwrap();
        let answer = match kept.runs.get_mut(&(space.clone(), run.clone())) {
            None => Err(NotKept::NoRun),
            Some(run) => self.wrote(run, write),
        };
        ready(answer)
    }
}
