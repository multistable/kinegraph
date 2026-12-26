// SPDX-License-Identifier: Apache-2.0
//! An adapter of both ports that keeps in memory, under one lock, and can be told to keep with one fault of this port. It keeps a start and a record through the adapter that `KeptRuns`' tests give its callers, held under that lock, and so passes that port's suite too; beside them it keeps what each start was kept with, its record's number, and whether its run ended.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::future::{Future, ready};
use std::num::NonZeroU64;
use std::sync::Mutex;

use access::Space;
use at_once::at_once;
use graphs::WorkflowName;
use kept_runs::{Keep, KeptParts, KeptRuns, KeptStart, NotKept, NotRead};
use kinegraph_kept_starts::{KeptStarts, Pending, Written};
use runs::record::RecordWrite;
use runs::{RunId, StartKey};

use crate::records::Keeping as Records;

/// A fault that the adapter keeps with, each against one clause of the port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    /// It answers that it is unavailable, at every read of this port.
    Unavailable,
    /// It answers that what it keeps cannot be read, at every read of this port.
    Unreadable,
    /// It reads no start back.
    NeverWritten,
    /// It reads a start back by its run's id, in whichever space keeps it.
    AnySpace,
    /// It lists as pending every start whose run has not ended, whatever its record's number.
    WhileLive,
    /// It lists the starts of pending runs in the order of their runs' ids.
    ByRun,
    /// It reads a start back after the write that ended its run.
    AfterTheEnd,
    /// It lists, of the starts of pending runs, those of the space of the first start that it kept alone.
    FirstSpaceAlone,
    /// It lists the starts of pending runs in the order of their instants' texts, not of the instants.
    ByText,
    /// It judges whether a start's run is pending by the least record's number of a start of its run's id, in whichever space keeps it.
    RecordById,
    /// It lists the starts of pending runs taken at one instant in the order of their runs' ids, then of their spaces.
    RunBeforeSpace,
    /// It lists the starts of pending runs in the order of their spaces, then of their instants.
    SpaceFirst,
    /// It compares runs' ids with each `-` left out.
    SkipsHyphens,
    /// It compares spaces' names with each `-` left out.
    SpaceSkipsHyphens,
}

/// What it keeps of a start beside the records' adapter.
struct Start {
    /// What the start was kept with.
    written: Written,
    /// The number of its run's record.
    number: NonZeroU64,
    /// Whether a write ended its run.
    ended: bool,
}

/// What it keeps, under its one lock.
#[derive(Default)]
struct Kept {
    /// Each run's start and record, as the adapter of `KeptRuns`' tests keeps them.
    records: Records,
    /// Each start that was kept, by its run's space and id.
    starts: BTreeMap<(Space, RunId), Start>,
    /// The space of the first start that it kept.
    first: Option<Space>,
}

/// An adapter of both ports that keeps in memory, with one fault where it is told one.
#[derive(Default)]
pub(crate) struct Keeping {
    /// The fault that it keeps with, where it has one.
    fault: Option<Fault>,
    /// What it keeps.
    kept: Mutex<Kept>,
}

impl Keeping {
    /// Returns an empty adapter that keeps with `fault`.
    pub(crate) fn with(fault: Fault) -> Self {
        Self {
            fault: Some(fault),
            kept: Mutex::default(),
        }
    }

    /// Whether it keeps with `fault`.
    fn has(&self, fault: Fault) -> bool {
        self.fault == Some(fault)
    }

    /// Returns what `answer` reads of what it keeps, or how a fault of this port answers a read.
    fn reading<T>(&self, answer: impl FnOnce(&Kept) -> T) -> Result<T, NotRead> {
        if self.has(Fault::Unavailable) {
            Err(NotRead::Unavailable)
        } else if self.has(Fault::Unreadable) {
            Err(NotRead::Unreadable)
        } else {
            Ok(answer(&self.kept.lock().unwrap()))
        }
    }

    /// Keeps `start` through the records' adapter, and beside it, where it was kept, what it was kept with.
    fn started(&self, space: &Space, start: &KeptStart) -> Result<Keep, NotKept> {
        let mut kept = self.kept.lock().unwrap();
        let answer = at_once(kept.records.start(space, start)).unwrap();
        if answer == Ok(Keep::Kept) {
            let written = Written {
                started: start.started.clone(),
                at: start.at,
                revision: start.revision.clone(),
            };
            let run = (space.clone(), start.started.run.clone());
            let kept_start = Start {
                written,
                number: NonZeroU64::MIN,
                ended: false,
            };
            kept.starts.insert(run, kept_start);
            kept.first.get_or_insert_with(|| space.clone());
        }
        answer
    }

    /// Writes `write` of `run` through the records' adapter, and, where it was kept, notes the number of the run's record and whether the write ended the run.
    fn wrote(&self, space: &Space, run: &RunId, write: &RecordWrite) -> Result<(), NotKept> {
        let mut kept = self.kept.lock().unwrap();
        at_once(kept.records.write(space, run, write)).unwrap()?;
        let none_after = kept.records.parts(space, run, Some(NonZeroU64::MAX));
        let number = at_once(none_after).unwrap().unwrap().unwrap().number;
        if let Some(start) = kept.starts.get_mut(&(space.clone(), run.clone())) {
            start.ended |= write.ends && write.number == number;
            start.number = number;
        }
        Ok(())
    }
}

impl KeptRuns for Keeping {
    fn named(
        &self,
        space: &Space,
        workflow: &WorkflowName,
        key: &StartKey,
    ) -> impl Future<Output = Result<Option<RunId>, NotRead>> + Send {
        let kept = self.kept.lock().unwrap();
        ready(at_once(kept.records.named(space, workflow, key)).unwrap())
    }

    fn start(
        &self,
        space: &Space,
        start: &KeptStart,
    ) -> impl Future<Output = Result<Keep, NotKept>> + Send {
        ready(self.started(space, start))
    }

    fn parts(
        &self,
        space: &Space,
        run: &RunId,
        after: Option<NonZeroU64>,
    ) -> impl Future<Output = Result<Option<KeptParts>, NotRead>> + Send {
        let kept = self.kept.lock().unwrap();
        ready(at_once(kept.records.parts(space, run, after)).unwrap())
    }

    fn write(
        &self,
        space: &Space,
        run: &RunId,
        write: &RecordWrite,
    ) -> impl Future<Output = Result<(), NotKept>> + Send {
        ready(self.wrote(space, run, write))
    }
}

impl KeptStarts for Keeping {
    fn written(
        &self,
        space: &Space,
        run: &RunId,
    ) -> impl Future<Output = Result<Option<Written>, NotRead>> + Send {
        ready(self.reading(|kept| {
            let found = if self.has(Fault::AnySpace) {
                let mut all = kept.starts.iter();
                all.find(|((_, id), _)| id == run).map(|(_, start)| start)
            } else {
                kept.starts.get(&(space.clone(), run.clone()))
            };
            let start = found?;
            let ended = start.ended && !self.has(Fault::AfterTheEnd);
            let unread = ended || self.has(Fault::NeverWritten);
            (!unread).then(|| start.written.clone())
        }))
    }

    fn pending(&self) -> impl Future<Output = Result<Vec<Pending>, NotRead>> + Send {
        ready(self.reading(|kept| {
            let mut pending = Vec::new();
            for ((space, run), start) in &kept.starts {
                let number = if self.has(Fault::RecordById) {
                    let same_id = kept.starts.iter().filter(|((_, id), _)| id == run);
                    same_id.map(|(_, start)| start.number).min().unwrap()
                } else {
                    start.number
                };
                let first = number == NonZeroU64::MIN || self.has(Fault::WhileLive);
                let shown = kept.first.as_ref() == Some(space) || !self.has(Fault::FirstSpaceAlone);
                if first && shown && !start.ended {
                    pending.push(Pending {
                        space: space.clone(),
                        run: run.clone(),
                        at: start.written.at,
                    });
                }
            }
            pending.sort_by(|one, two| self.ordered(one, two));
            pending
        }))
    }
}

impl Keeping {
    /// Returns how `one` and `two` of the starts of pending runs are ordered: by their instants, then their spaces, then their runs' ids, or as its fault orders them.
    fn ordered(&self, one: &Pending, two: &Pending) -> Ordering {
        let hyphenless = |run: &RunId| run.0.replace('-', "");
        if self.has(Fault::ByRun) {
            one.run.cmp(&two.run)
        } else if self.has(Fault::ByText) {
            let text =
                |start: &Pending| (start.at.to_string(), start.space.clone(), start.run.clone());
            text(one).cmp(&text(two))
        } else if self.has(Fault::RunBeforeSpace) {
            (one.at, &one.run, &one.space).cmp(&(two.at, &two.run, &two.space))
        } else if self.has(Fault::SpaceFirst) {
            (&one.space, one.at, &one.run).cmp(&(&two.space, two.at, &two.run))
        } else if self.has(Fault::SkipsHyphens) {
            let skipped = |start: &Pending| (start.at, start.space.clone(), hyphenless(&start.run));
            skipped(one).cmp(&skipped(two))
        } else if self.has(Fault::SpaceSkipsHyphens) {
            let skipped = |start: &Pending| {
                let space = start.space.as_str().replace('-', "");
                (start.at, space, start.run.clone())
            };
            skipped(one).cmp(&skipped(two))
        } else {
            (one.at, &one.space, &one.run).cmp(&(two.at, &two.space, &two.run))
        }
    }
}
