// SPDX-License-Identifier: Apache-2.0
//! A run of the runners' fixture walked as a runner walks it, by the machine's own steps from the record that its start wrote, in the space `shop`: the writes of the local runner's own port that the tests keep.

use std::num::{NonZeroU32, NonZeroU64};

use graphs::Name;
use kept_live_runs::{HandOut, StepWrite};
use kept_runs::KeptStart;
use machine::{Seen, apply, judge_start, record_after, record_at_start};
use runner::Case;
use runs::record::{Record, RecordWrite, Worker};
use runs::{Attempt, Command, Instant, Labels, Occurrence, RunId, Settled, State};

use crate::made::shop;

/// A run as the tests walk it: its case, what the runner saw of its start, the machine's state after the last step, the record that the store holds, each occurrence recorded, how many were taken, and each attempt that a step asked for.
pub(crate) struct Walk {
    /// The case whose document it runs.
    case: Case,
    /// Its id.
    pub(crate) run: RunId,
    /// What the runner saw of its start.
    seen: Seen,
    /// The machine's state after the last step, none before the first.
    state: Option<State>,
    /// The record that the store holds.
    record: Record,
    /// Each occurrence recorded, with its number and instant, the start's `started` first.
    recorded: Vec<(NonZeroU64, Instant, Occurrence)>,
    /// How many were taken.
    taken: u64,
    /// Each attempt that a step asked for.
    attempts: Vec<Attempt>,
}

impl Walk {
    /// Returns the run `run` in `shop` of the fixture's case `case`, started at `at`, and the start that keeps it.
    pub(crate) fn start(case: &str, run: &str, at: Instant) -> (Self, KeptStart) {
        let case = (runner::cases().into_iter())
            .find(|each| each.name == case)
            .unwrap();
        let graph = case.graph().unwrap();
        let run = RunId(run.to_owned());
        let started = judge_start(&graph, run.clone(), shop(), None, case.event.clone()).unwrap();
        let seen = Seen {
            workflow: graph.name().clone(),
            key: None,
            started_by: None,
            labels: Labels::default(),
        };
        let record = record_at_start(graph.digest(), &started, at, &seen);
        let start = KeptStart {
            workflow: graph.name().clone(),
            key: None,
            revision: graph.digest().clone(),
            started: started.clone(),
            at,
            record: RecordWrite::of(&record, None),
        };
        let walk = Self {
            case,
            run,
            seen,
            state: None,
            record,
            recorded: vec![(NonZeroU64::MIN, at, Occurrence::Started(started))],
            taken: 0,
            attempts: Vec::new(),
        };
        (walk, start)
    }

    /// Returns the step that takes the next occurrence, at the instant at which it was recorded, and notes it as kept.
    pub(crate) fn step(&mut self) -> StepWrite {
        let graph = self.case.graph().unwrap();
        let (number, at, occurrence) = (self.recorded.iter())
            .find(|(number, _, _)| number.get() == self.taken + 1)
            .unwrap();
        let step = apply(&graph, graph.digest(), self.state.as_ref(), occurrence, *at).unwrap();
        let after = record_after(&self.record, &graph, occurrence, *at, &step, &self.seen);
        let written = StepWrite::new(*number, &step.commands, &self.record, &after).unwrap();
        for command in &step.commands {
            match command {
                Command::Run(attempt) => self.attempts.push(attempt.clone()),
                Command::SetTimer { key: _, at: _ } | Command::Finish { key: _, ended: _ } => {}
            }
        }
        self.state = Some(step.state);
        self.record = after;
        self.taken += 1;
        written
    }

    /// Returns the hand-out of the newest attempt at `at` to the tests' worker, and notes it as kept.
    pub(crate) fn hand_out(&mut self, at: Instant) -> HandOut {
        let worker = Worker {
            name: "refunds-1".to_owned(),
            build: "4fc4313".to_owned(),
        };
        let key = self.attempt().key.clone();
        let (hand_out, after) = HandOut::new(&self.record, key, Some(&worker), at).unwrap();
        self.record = after;
        hand_out
    }

    /// Notes that the store recorded `occurrence` for the run at `at`, as its next.
    pub(crate) fn recorded(&mut self, occurrence: Occurrence, at: Instant) {
        let (last, _, _) = self.recorded.last().unwrap();
        self.recorded.push((last.saturating_add(1), at, occurrence));
    }

    /// Returns the newest attempt that a step asked for.
    pub(crate) fn attempt(&self) -> &Attempt {
        self.attempts.last().unwrap()
    }

    /// Returns how the case settles the first attempt of `node`.
    pub(crate) fn settlement(&self, node: &str) -> Settled {
        (self.case)
            .settlement(&Name(node.to_owned()), NonZeroU32::MIN)
            .unwrap()
            .clone()
    }

    /// Returns a write of the port that keeps the runs past the record that the store holds, which ends the run: the run's own fields again, changed at the next number.
    pub(crate) fn ending(&self) -> RecordWrite {
        let number = self.record.number.saturating_add(1);
        let mut run = RecordWrite::of(&self.record, None);
        run.parts
            .retain(|part| part.kind == runs::record::PartKind::RUN);
        for part in &mut run.parts {
            part.changed = number;
        }
        RecordWrite {
            number,
            parts: run.parts,
            ends: true,
        }
    }
}
