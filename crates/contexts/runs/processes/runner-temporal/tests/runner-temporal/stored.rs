// SPDX-License-Identifier: Apache-2.0
//! What keeps the runs and their starts in the tests of the program: the adapter in memory of `ports/kept-starts`, through which each call goes but the readings of a start or of a record that a test asks to fail, each answered with the fault that the test gives, and the writes of the record that a test asks to be lost, each of which goes to the adapter in memory of `ports/kept-runs` that keeps with `Fault::Unavailable`; the number of each write that reached it, in their order; and the number of the last write that was made, on which a test waits.

use std::collections::VecDeque;
use std::future::{Future, ready};
use std::num::NonZeroU64;
use std::sync::{Mutex, PoisonError};

use at_once::at_once;
use kinegraph_access::Space;
use kinegraph_graphs::WorkflowName;
use kinegraph_kept_runs::{Keep, KeptParts, KeptRuns, KeptStart, NotKept, NotRead};
use kinegraph_kept_starts::{KeptStarts, Waiting, Written};
use kinegraph_runs::record::RecordWrite;
use kinegraph_runs::{RunId, StartKey};
use tokio::sync::watch;

use crate::keeping_starts::Keeping as Starts;
use crate::records::{Fault, Keeping as Records};

/// What a reading of a run's record is answered with, in place of what is kept.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Unkept {
    /// The fault of a read that the store did not serve, or cannot read back.
    NotRead(NotRead),
    /// That no record of the run is kept.
    Nowhere,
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
    /// How many writes are still to be lost.
    to_lose: Mutex<u32>,
    /// The number of each write that reached it, in their order.
    tried: Mutex<Vec<u64>>,
    /// The number of the last write that was made.
    made: watch::Sender<u64>,
}

impl Default for Stored {
    fn default() -> Self {
        Self::losing(0)
    }
}

impl Stored {
    /// Returns an empty one that loses the first `writes` writes of the record that reach it.
    pub(crate) fn losing(writes: u32) -> Self {
        Self {
            kept: Starts::default(),
            refusing: Records::with(Fault::Unavailable),
            starts: Mutex::default(),
            records: Mutex::default(),
            to_lose: Mutex::new(writes),
            tried: Mutex::default(),
            made: watch::channel(0).0,
        }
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

    /// Returns the number of each write that reached it, in their order, those that it lost among them.
    pub(crate) fn tried(&self) -> Vec<u64> {
        self.tried
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Waits until a write numbered `number` or later was made.
    pub(crate) async fn made(&self, number: u64) {
        let mut made = self.made.subscribe();
        made.wait_for(|made| *made >= number).await.unwrap();
    }

    /// Returns whether the write that reaches it now is one to lose, and counts it lost.
    fn loses(&self) -> bool {
        let mut to_lose = self.to_lose.lock().unwrap_or_else(PoisonError::into_inner);
        let loses = *to_lose > 0;
        *to_lose = to_lose.saturating_sub(1);
        loses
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
        (self.tried.lock().unwrap_or_else(PoisonError::into_inner)).push(number);
        if self.loses() {
            return ready(at_once(self.refusing.write(space, run, write)).unwrap());
        }
        let written = at_once(self.kept.write(space, run, write)).unwrap();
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
        ready(at_once(self.kept.written(space, run)).unwrap())
    }

    fn waiting(&self) -> impl Future<Output = Result<Vec<Waiting>, NotRead>> + Send {
        ready(at_once(self.kept.waiting()).unwrap())
    }
}
