// SPDX-License-Identifier: Apache-2.0
//! The runs that the tests of runs' adapters keep, walked by the walk that the port of live runs gives beside its suite (`kept_live_runs::walking`), each in the space `shop`: a start, and each step and hand-out made and noted as kept; a message that the tests record; and the instants at which the tests make their calls. It names no type of an adapter's: the tests of each adapter take this file by its path.

use std::time::Duration;

use graphs::Name;
use kept_live_runs::walking::{Kit, Walk, Walked};
use kept_live_runs::{HandOut, KeptLiveRuns, StepWrite};
use kept_runs::{KeptRuns, KeptStart};
use runs::record::{RecordWrite, Worker};
use runs::{ArrivalId, Instant, Message, MessageFor, Occurrence, Sender};
use serde_json::json;

use crate::made::shop;

/// Returns the instant `seconds` past noon on 24 December 2026, at which the tests of live runs make their calls.
pub(crate) fn at(seconds: u64) -> Instant {
    let noon: Instant = "2026-12-24T12:00:00Z".parse().unwrap();
    noon.later_by(Duration::from_secs(seconds))
}

/// Returns a message of the id `id`, for a receive that no document of the port's walk has.
pub(crate) fn told(id: &str) -> Message {
    Message {
        id: ArrivalId(id.to_owned()),
        r#for: MessageFor::Receive(Name("nudge".to_owned())),
        sender: Sender::Principal("billing".to_owned()),
        payload: json!({"by": "Ada"}),
    }
}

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
pub(crate) async fn settled<'a>(
    tables: &(impl KeptRuns + KeptLiveRuns),
    kit: &'a Kit,
    run: &str,
) -> Walk<'a> {
    let (mut walk, start) = begin(&kit.thin, run, at(0));
    tables.start(&shop(), &start).await.unwrap();
    tables.step(&shop(), &walk.step()).await.unwrap();
    let hand_out = walk.handing(&kit.worker, at(0));
    tables.hand_out(&shop(), &hand_out).await.unwrap();
    let key = walk.attempt("refund").unwrap().key.clone();
    let settlement = kit.refunded.clone();
    (tables.record_settled(&shop(), &walk.run, &key, &settlement, at(1)))
        .await
        .unwrap();
    walk.recorded(Occurrence::AttemptSettled { key, settlement }, at(1));
    walk
}
