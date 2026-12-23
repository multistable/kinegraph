// SPDX-License-Identifier: Apache-2.0
//! The writes of a generated run's record that the record's laws read: one after each step, worked out from the record before it, and one after each hand-out that follows the step, of each attempt that waits in the record and is ready at the step's instant.

use graphs::{Name, WorkflowName};
use kinegraph_machine::{Seen, Step, attempt_key, record_after, record_handed_out};
use runs::record::{Attempt, Firing, Open, Record, Worker};
use runs::{Instant, Occurrence, State, Tag};

use crate::laws::cases::{Case, steps};

/// One write of a generated run's record after a step: the occurrence and its instant, the state before the step and the step, the record before it, after the hand-outs of the step before, the record after it, and the record after each hand-out that follows it, in order.
pub(super) struct Write<'c> {
    pub(super) occurrence: &'c Occurrence,
    pub(super) at: Instant,
    pub(super) state: Option<State>,
    pub(super) step: Step,
    pub(super) before: Option<Record>,
    pub(super) after: Record,
    pub(super) handed: Vec<Record>,
}

impl Write<'_> {
    /// Returns each record that the write and the hand-outs after it gave, each beside the record before it: the step's, and then each hand-out's.
    pub(super) fn pairs(&self) -> Vec<(Option<&Record>, &Record)> {
        let befores = (std::iter::once(&self.after)).chain(&self.handed).map(Some);
        (std::iter::once((self.before.as_ref(), &self.after)))
            .chain(befores.zip(&self.handed))
            .collect()
    }
}

/// Returns what the runner saw of every generated run: the workflow `graph`, with no key and no principal.
pub(super) fn seen() -> Seen {
    Seen {
        workflow: WorkflowName::written("graph").unwrap(),
        key: None,
        started_by: None,
    }
}

/// Returns the firing of `firings` whose node and tag are `node` and `tag`.
pub(super) fn find<'f>(firings: &'f [Firing], node: &Name, tag: &Tag) -> Option<&'f Firing> {
    (firings.iter()).find(|firing| firing.node == *node && firing.tag == *tag)
}

/// Returns the newest attempt that the firing of `node` under `tag` in `record` holds, where it holds one.
pub(super) fn newest<'r>(record: &'r Record, node: &Name, tag: &Tag) -> Option<&'r Attempt> {
    find(&record.firings, node, tag)?
        .work
        .as_ref()?
        .attempts
        .last()
}

/// Returns each write of the record of `case`'s run, after each of its steps, worked out from the record before it; after each, every attempt that waits in the record and is ready at the step's instant is handed out at that instant to the worker `w1` of the build `b1`, one job after another in the order of the run's open jobs, so an attempt that is not yet ready waits for a later step whose instant has reached its `ready_at`; and the next step's record is worked out from the record that the last hand-out gave.
pub(super) fn writes(case: &Case) -> Vec<Write<'_>> {
    let seen = seen();
    let mut before: Option<Record> = None;
    let mut writes = Vec::new();
    for ((state, step), (occurrence, at)) in steps(&case.graph, &case.occurrences, None)
        .into_iter()
        .zip(&case.occurrences)
    {
        let after = record_after(before.as_ref(), &case.graph, occurrence, *at, &step, &seen);
        let handed = hand_outs(&after, *at);
        writes.push(Write {
            occurrence,
            at: *at,
            state,
            step,
            before: before.replace(handed.last().unwrap_or(&after).clone()),
            after,
            handed,
        });
    }
    writes
}

/// Returns the record after each hand-out, at `at`, of an attempt that waits in `record`, newest at its job, neither handed out nor ended, and ready at `at`, one after another in the order of the run's open jobs, each worked out from the one before it.
fn hand_outs(record: &Record, at: Instant) -> Vec<Record> {
    let worker = Worker {
        name: "w1".to_owned(),
        build: "b1".to_owned(),
    };
    (record.run.open.iter()).fold(Vec::new(), |mut handed: Vec<Record>, open| {
        let Open::Job {
            node,
            tag,
            key,
            kind: _,
            handed_out: _,
        } = open
        else {
            return handed;
        };
        let waits = newest(record, node, tag).filter(|newest| {
            newest.handed_out_at.is_none() && newest.ended_at.is_none() && newest.ready_at <= at
        });
        if let Some(newest) = waits {
            let last = handed.last().unwrap_or(record);
            let attempt = attempt_key(key, newest.attempt);
            handed.push(record_handed_out(last, &attempt, Some(&worker), at));
        }
        handed
    })
}
