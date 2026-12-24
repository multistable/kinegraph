// SPDX-License-Identifier: Apache-2.0
//! The runs that the tests keep, walked by the walk that the port of live runs gives beside its suite (`kept_live_runs::walking`), each in the space `shop`: a start, and each step and hand-out made and noted as kept.

use kept_live_runs::walking::{Made, Walk, Walked};
use kept_live_runs::{HandOut, StepWrite};
use kept_runs::KeptStart;
use runs::Instant;
use runs::record::{RecordWrite, Worker};

use crate::made::shop;

/// Returns what the port's walk runs.
pub(crate) fn made() -> Made {
    Made::new().unwrap()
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

    /// Returns the hand-out of the attempt at `refund` at `at` to the tests' worker, and notes it as kept.
    fn handing(&mut self, at: Instant) -> HandOut;

    /// Returns a write of the port that keeps the runs past the record that the store holds, which ends the run.
    fn ending(&self) -> RecordWrite;
}

impl Walking for Walk<'_> {
    fn step(&mut self) -> StepWrite {
        let (step, stepped) = self.next_step().unwrap();
        self.stepped(stepped);
        step
    }

    fn handing(&mut self, at: Instant) -> HandOut {
        let worker = Worker {
            name: "refunds-1".to_owned(),
            build: "4fc4313".to_owned(),
        };
        let (hand_out, record) = self.hand_out("refund", Some(&worker), at).unwrap();
        self.handed_out(record);
        hand_out
    }

    fn ending(&self) -> RecordWrite {
        let mut end = self.past().unwrap();
        end.ends = true;
        end
    }
}
