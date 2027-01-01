// SPDX-License-Identifier: Apache-2.0
//! What keeps the runs and their starts in the tests of the program: the adapter in memory of `ports/kept-starts`, through which each call goes but the readings of a start or of a record that a test asks to fail, each answered with the fault that the test gives, the readings of a start while a test holds them, and the lists of the starts of pending runs that a test asks to fail, whose count a test waits on and whose instants on a clock that a test gives it are kept, and the first try of each write of the record, where a test asks for it to be lost, which goes to the adapter in memory of `ports/kept-runs` that keeps with `Fault::Unavailable`, or for its answer to be lost, which is kept and answered as one that the store did not serve; the number of each try of a write that reached it, in their order, with whether it was answered as made; the number of each try that changed the record; and the number of the last write that was made, on which a test waits.

use std::collections::{BTreeSet, VecDeque};
use std::future::{Future, ready};
use std::num::NonZeroU64;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use at_once::at_once;
use kinegraph_access::Space;
use kinegraph_graphs::WorkflowName;
use kinegraph_kept_runs::{Keep, KeptParts, KeptRuns, KeptStart, NotKept, NotRead};
use kinegraph_kept_starts::{KeptStarts, Pending, Written};
use kinegraph_runner::Clock;
use kinegraph_runs::record::RecordWrite;
use kinegraph_runs::{Instant, RunId, StartKey};
use tokio::sync::watch;

use crate::keeping_starts::Keeping as Starts;
use crate::limits::begins;
use crate::moved::MovedClock;
use crate::records::{Fault, Keeping as Records};

/// What a reading of a run's record is answered with, in place of what is kept.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Unkept {
    /// The fault of a read that the store did not serve, or cannot read back.
    NotRead(NotRead),
    /// That no record of the run is kept.
    Nowhere,
}

/// Which tries of the record's writes that reach it are lost, or which tries' answers.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Losing {
    /// None.
    Nothing,
    /// The first try of each write, by its number.
    FirstTries,
    /// The answer to the first try of each write, by its number: the write is kept.
    FirstAnswers,
    /// Each try of each write, which is answered as of a run that is not kept.
    EveryRun,
}

/// What keeps the runs and their starts, as the crate's head says.
pub(crate) struct Stored {
    /// The adapter that keeps them.
    kept: Starts,
    /// The adapter to which each write that is lost goes, which serves none.
    refusing: Records,
    /// The faults with which the next readings of a written start are answered, one each, in their order.
    starts: Mutex<VecDeque<NotRead>>,
    /// What the next readings of a record are answered with, one each, in their order.
    records: Mutex<VecDeque<Unkept>>,
    /// Which tries of the record's writes are lost.
    losing: Losing,
    /// The number of each write of which a try was lost.
    lost: Mutex<BTreeSet<u64>>,
    /// The number of each try of a write that reached it, in their order, with whether it was answered as made.
    tried: Mutex<Vec<(u64, bool)>>,
    /// The number of each try of a write that changed what is kept of its run's record, in their order.
    changed: Mutex<Vec<u64>>,
    /// The number of the last write that was answered as made.
    made: watch::Sender<u64>,
    /// Whether each reading of a written start is answered as one that the store did not serve, until a test lets them go.
    held: AtomicBool,
    /// The faults with which the next lists of the starts of pending runs are answered, one each, in their order.
    listed: Mutex<VecDeque<NotRead>>,
    /// How many lists of the starts of pending runs were asked for.
    looks: watch::Sender<u64>,
    /// The clock on which the instant of each list is read, where a test gives one.
    timed: OnceLock<Arc<MovedClock>>,
    /// The instant of each list of the starts of pending runs on that clock, in their order.
    listed_at: Mutex<Vec<Instant>>,
}

impl Default for Stored {
    fn default() -> Self {
        Self::losing(Losing::Nothing)
    }
}

impl Stored {
    /// Returns an empty one that loses the tries of the record's writes that `losing` says.
    pub(crate) fn losing(losing: Losing) -> Self {
        Self {
            kept: Starts::default(),
            refusing: Records::with(Fault::Unavailable),
            starts: Mutex::default(),
            records: Mutex::default(),
            losing,
            lost: Mutex::default(),
            tried: Mutex::default(),
            changed: Mutex::default(),
            made: watch::channel(0).0,
            held: AtomicBool::new(false),
            listed: Mutex::default(),
            looks: watch::channel(0).0,
            timed: OnceLock::new(),
            listed_at: Mutex::default(),
        }
    }

    /// Answers each reading of a written start, from now on, as one that the store did not serve, until [`Stored::let_starts_go`].
    pub(crate) fn hold_starts(&self) {
        self.held.store(true, Ordering::SeqCst);
    }

    /// Answers each reading of a written start, from now on, with what is kept.
    pub(crate) fn let_starts_go(&self) {
        self.held.store(false, Ordering::SeqCst);
    }

    /// Answers the next lists of the starts of pending runs with `faults`, one each, in their order.
    pub(crate) fn fail_lists(&self, faults: &[NotRead]) {
        let mut listed = self.listed.lock().unwrap_or_else(PoisonError::into_inner);
        listed.extend(faults.iter().copied());
    }

    /// Reads the instant of each list of the starts of pending runs, from now on, on `clock`.
    pub(crate) fn time_lists_by(&self, clock: &Arc<MovedClock>) {
        let _ = self.timed.set(Arc::clone(clock));
    }

    /// Returns the instant of each list of the starts of pending runs that was asked for on the clock that [`Stored::time_lists_by`] gave, in their order.
    pub(crate) fn listed_at(&self) -> Vec<Instant> {
        (self
            .listed_at
            .lock()
            .unwrap_or_else(PoisonError::into_inner))
        .clone()
    }

    /// Waits until the starts of pending runs were asked for `looks` times or more: once a look is the next after another, the other's starts were each carried out.
    pub(crate) async fn looked(&self, looks: u64) {
        begins("the wait for a look");
        let mut looked = self.looks.subscribe();
        looked.wait_for(|looked| *looked >= looks).await.unwrap();
    }

    /// Answers the next readings of a written start with `faults`, one each, in their order.
    pub(crate) fn fail_starts(&self, faults: &[NotRead]) {
        let mut kept = self.starts.lock().unwrap_or_else(PoisonError::into_inner);
        kept.extend(faults.iter().copied());
    }

    /// Answers the next readings of a record with `answers`, one each, in their order.
    pub(crate) fn fail_records(&self, answers: &[Unkept]) {
        let mut kept = self.records.lock().unwrap_or_else(PoisonError::into_inner);
        kept.extend(answers.iter().copied());
    }

    /// Returns the number of each try of a write that reached it, in their order, with whether it was answered as made.
    pub(crate) fn tried(&self) -> Vec<(u64, bool)> {
        self.tried
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Returns the number of each try of a write that changed what is kept of its run's record, in their order.
    pub(crate) fn changed(&self) -> Vec<u64> {
        self.changed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Waits until a write numbered `number` or later was answered as made.
    pub(crate) async fn made(&self, number: u64) {
        begins("the wait for a write of a record");
        let mut made = self.made.subscribe();
        made.wait_for(|made| *made >= number).await.unwrap();
    }

    /// Returns what is lost of the try of the write numbered `number` that reaches it now, and counts it lost: nothing of a try after the first, but where each is lost.
    fn loses(&self, number: u64) -> Losing {
        match self.losing {
            Losing::Nothing | Losing::EveryRun => self.losing,
            Losing::FirstTries | Losing::FirstAnswers => {
                let mut lost = self.lost.lock().unwrap_or_else(PoisonError::into_inner);
                if lost.insert(number) {
                    self.losing
                } else {
                    Losing::Nothing
                }
            }
        }
    }

    /// Makes the write `write` of the record of `run` in `space` over what is kept, notes its number where it changed the record, and returns its answer.
    fn keeps(&self, space: &Space, run: &RunId, write: &RecordWrite) -> Result<(), NotKept> {
        let record = || at_once(self.kept.parts(space, run, None)).unwrap();
        let before = record();
        let answer = at_once(self.kept.write(space, run, write)).unwrap();
        if record() != before {
            (self.changed.lock().unwrap_or_else(PoisonError::into_inner)).push(write.number.get());
        }
        answer
    }
}

impl KeptRuns for Stored {
    fn named(
        &self,
        space: &Space,
        workflow: &WorkflowName,
        key: &StartKey,
    ) -> impl Future<Output = Result<Option<RunId>, NotRead>> + Send {
        ready(at_once(self.kept.named(space, workflow, key)).unwrap())
    }

    fn start(
        &self,
        space: &Space,
        start: &KeptStart,
    ) -> impl Future<Output = Result<Keep, NotKept>> + Send {
        ready(at_once(self.kept.start(space, start)).unwrap())
    }

    fn parts(
        &self,
        space: &Space,
        run: &RunId,
        after: Option<NonZeroU64>,
    ) -> impl Future<Output = Result<Option<KeptParts>, NotRead>> + Send {
        let answer = (self.records.lock().unwrap_or_else(PoisonError::into_inner)).pop_front();
        match answer {
            Some(Unkept::NotRead(fault)) => ready(Err(fault)),
            Some(Unkept::Nowhere) => ready(Ok(None)),
            None => ready(at_once(self.kept.parts(space, run, after)).unwrap()),
        }
    }

    fn write(
        &self,
        space: &Space,
        run: &RunId,
        write: &RecordWrite,
    ) -> impl Future<Output = Result<(), NotKept>> + Send {
        let number = write.number.get();
        let written = match self.loses(number) {
            Losing::Nothing => self.keeps(space, run, write),
            Losing::FirstTries => at_once(self.refusing.write(space, run, write)).unwrap(),
            Losing::FirstAnswers => (self.keeps(space, run, write)).and(Err(NotKept::Unavailable)),
            Losing::EveryRun => Err(NotKept::NoRun),
        };
        let tried = (number, written.is_ok());
        (self.tried.lock().unwrap_or_else(PoisonError::into_inner)).push(tried);
        if written.is_ok() {
            self.made.send_modify(|made| *made = (*made).max(number));
        }
        ready(written)
    }
}

impl KeptStarts for Stored {
    fn written(
        &self,
        space: &Space,
        run: &RunId,
    ) -> impl Future<Output = Result<Option<Written>, NotRead>> + Send {
        let fault = (self.starts.lock().unwrap_or_else(PoisonError::into_inner)).pop_front();
        if let Some(fault) = fault {
            return ready(Err(fault));
        }
        if self.held.load(Ordering::SeqCst) {
            return ready(Err(NotRead::Unavailable));
        }
        ready(at_once(self.kept.written(space, run)).unwrap())
    }

    fn pending(&self) -> impl Future<Output = Result<Vec<Pending>, NotRead>> + Send {
        if let Some(clock) = self.timed.get() {
            (self
                .listed_at
                .lock()
                .unwrap_or_else(PoisonError::into_inner))
            .push(clock.now());
        }
        self.looks.send_modify(|looks| *looks += 1);
        let fault = (self.listed.lock().unwrap_or_else(PoisonError::into_inner)).pop_front();
        match fault {
            Some(fault) => ready(Err(fault)),
            None => ready(at_once(self.kept.pending()).unwrap()),
        }
    }
}
