// SPDX-License-Identifier: Apache-2.0
//! The writes of a generated run's record that the record's laws read: one after each step, worked out from the record before it, and one after each hand-out that follows the step, of each attempt that waits in the record, offered at the step's instant and, where it is not yet ready then, handed out at its own `ready_at`.

use graphs::{Name, WorkflowName};
use kinegraph_machine::{Seen, Step, attempt_key, record_after, record_handed_out};
use runs::record::{Attempt, Firing, Open, Record, Worker};
use runs::{AttemptKey, Instant, Occurrence, State, Tag};

use crate::laws::cases::{Case, steps};
use crate::record::at_start;

/// One write of a generated run's record after a step: the occurrence and its instant, the state before the step and the step, the record before it, after the hand-outs of the step before or as the start wrote it, the record after it, and the record after each hand-out that follows it, in order.
pub(super) struct Write<'c> {
    pub(super) occurrence: &'c Occurrence,
    pub(super) at: Instant,
    pub(super) state: Option<State>,
    pub(super) step: Step,
    pub(super) before: Record,
    pub(super) after: Record,
    pub(super) handed: Vec<Record>,
}

impl Write<'_> {
    /// Returns each record that the write and the hand-outs after it gave, each beside the record before it: the step's, and then each hand-out's.
    pub(super) fn pairs(&self) -> Vec<(&Record, &Record)> {
        let befores = (std::iter::once(&self.after)).chain(&self.handed);
        (std::iter::once((&self.before, &self.after)))
            .chain(befores.zip(&self.handed))
            .collect()
    }
}

/// Returns what the runner saw of every generated run: the workflow `graph`, with no key, no principal and no label.
pub(super) fn seen() -> Seen {
    Seen {
        workflow: WorkflowName::written("graph").unwrap(),
        key: None,
        started_by: None,
        labels: runs::Labels::default(),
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

/// Returns each write of the record of `case`'s run, after each of its steps, worked out from the record before it, the first from the record that the run's start wrote; after each, every attempt that waits in the record is offered at the step's instant to the worker `w1` of the build `b1`, one job after another in the order of the run's open jobs, and the crate refuses those that are not yet ready; each of those is then handed out at its own `ready_at`, which comes before the next occurrence, so every attempt is handed out before a step settles it; and the next step's record is worked out from the record that the last hand-out gave.
pub(super) fn writes(case: &Case) -> Vec<Write<'_>> {
    let seen = seen();
    let (first, first_at) = case.occurrences.first().unwrap();
    let mut before = at_start(first, *first_at, &seen);
    let mut writes = Vec::new();
    for ((state, step), (occurrence, at)) in steps(&case.graph, &case.occurrences, None)
        .into_iter()
        .zip(&case.occurrences)
    {
        let after = record_after(&before, &case.graph, occurrence, *at, &step, &seen);
        let handed = hand_outs(&after, *at);
        writes.push(Write {
            occurrence,
            at: *at,
            state,
            step,
            before: std::mem::replace(&mut before, handed.last().unwrap_or(&after).clone()),
            after,
            handed,
        });
    }
    writes
}

/// Returns the record after each hand-out of an attempt that waits in `record`, newest at its job, neither handed out nor ended, each worked out from the one before it: first each such attempt is offered at `at`, one job after another in the order of the run's open jobs, and the crate refuses those that are not yet ready, giving back the record as it stood; then each attempt that still waits is handed out at its own `ready_at`, in the order of those instants, as a runner hands out an attempt once it is ready and before a worker settles it (local §4).
fn hand_outs(record: &Record, at: Instant) -> Vec<Record> {
    let worker = Worker {
        name: "w1".to_owned(),
        build: "b1".to_owned(),
    };
    let mut handed: Vec<Record> = Vec::new();
    for (attempt, _) in waiting(record) {
        let last = handed.last().unwrap_or(record);
        handed.push(record_handed_out(last, &attempt, Some(&worker), at));
    }
    let mut later = waiting(handed.last().unwrap_or(record));
    later.sort_by_key(|(_, ready_at)| *ready_at);
    for (attempt, ready_at) in later {
        let last = handed.last().unwrap_or(record);
        handed.push(record_handed_out(last, &attempt, Some(&worker), ready_at));
    }
    handed
}

/// Returns the key and the `ready_at` of each attempt that waits in `record`, newest at its job, neither handed out nor ended, in the order of the run's open jobs.
fn waiting(record: &Record) -> Vec<(AttemptKey, Instant)> {
    (record.run.open.iter())
        .filter_map(|open| {
            let Open::Job {
                node,
                tag,
                key,
                kind: _,
                handed_out: _,
            } = open
            else {
                return None;
            };
            newest(record, node, tag)
                .filter(|newest| newest.handed_out_at.is_none() && newest.ended_at.is_none())
                .map(|newest| (attempt_key(key, newest.attempt), newest.ready_at))
        })
        .collect()
}
