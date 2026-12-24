// SPDX-License-Identifier: Apache-2.0
//! The runs that the tests keep, walked by the walk that the port of live runs gives beside its suite (`kept_live_runs::walking`), each in the space `shop`: a start, and each step and hand-out made and noted as kept.

use at_once::at_once;
use kept_live_runs::walking::{Kit, Walk, Walked};
use kept_live_runs::{HandOut, KeptLiveRuns, StepWrite};
use kept_runs::{KeptRuns, KeptStart};
use kinegraph_runs_sqlite::Tables;
use runs::record::{RecordWrite, Worker};
use runs::{Instant, Occurrence};

use crate::files::at;
use crate::made::shop;

/// Returns what the port's walk runs.
pub(crate) fn kit() -> Kit {
    Kit::new().unwrap()
}

/// Returns the run `run` in `shop` of `walked`'s graph, started at `at`, and the start that keeps it.
pub(crate) fn begin<'a>(walked: &'a Walked, run: &str, at: Instant) -> (Walk<'a>, KeptStart) {
    let walk = Walk::start(walked, &shop(), run, at).unwrap();
    let start = walk.kept_start().clone();
    (walk, start)
}

/// What the tests make of a walk beside what it gives.
pub(crate) trait Walking {
    /// Returns the step that takes the next occurrence, and notes it as kept.
    fn step(&mut self) -> StepWrite;

    /// Returns the hand-out of the attempt at `refund` at `at` to `worker`, and notes it as kept.
    fn handing(&mut self, worker: &Worker, at: Instant) -> HandOut;

    /// Returns a write of the port that keeps the runs past the record that the store holds, which ends the run.
    fn ending(&self) -> RecordWrite;
}

impl Walking for Walk<'_> {
    fn step(&mut self) -> StepWrite {
        let (step, stepped) = self.next_step().unwrap();
        self.stepped(stepped);
        step
    }

    fn handing(&mut self, worker: &Worker, at: Instant) -> HandOut {
        let (hand_out, record) = self.hand_out("refund", Some(worker), at).unwrap();
        self.handed_out(record);
        hand_out
    }

    fn ending(&self) -> RecordWrite {
        let mut end = self.past().unwrap();
        end.ends = true;
        end
    }
}

/// Walks the run `run` of the thin workflow in `tables` to its one attempt handed out and its settlement recorded, not yet taken; returns the walk.
pub(crate) fn settled<'a>(tables: &Tables, kit: &'a Kit, run: &str) -> Walk<'a> {
    let (mut walk, start) = begin(&kit.thin, run, at(0));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &walk.step()))
        .unwrap()
        .unwrap();
    let hand_out = walk.handing(&kit.worker, at(0));
    at_once(tables.hand_out(&shop(), &hand_out))
        .unwrap()
        .unwrap();
    let key = walk.attempt("refund").unwrap().key.clone();
    let settlement = kit.refunded.clone();
    at_once(tables.record_settled(&shop(), &walk.run, &key, &settlement, at(1)))
        .unwrap()
        .unwrap();
    walk.recorded(Occurrence::AttemptSettled { key, settlement }, at(1));
    walk
}
