// SPDX-License-Identifier: Apache-2.0
//! The record after an attempt is handed out (record §1, §2.3), which the local runner writes in the hand-out's own transaction (local §4). A hand-out is no step: the machine does not take it, and the record alone says it.

use runs::record::{Attempt, Firing, Open, Record, Worker};
use runs::{AttemptKey, Instant, JobKey};

use super::run::handed_out;
use crate::{attempt_key, job_key};

/// Returns the record after the attempt `attempt` was handed out at `at`, to `worker` where it was handed out to one, of the run whose record was `before` (record §1, §2.3): the attempt says `handed_out_at`, and `worker` where one was given, as an attempt at the server's own work names none (local §4); each of the run's `open` entries for a job says `handed_out` as the firings then say it of its firing, by the rule that a step's record follows (record §2.6), so its job's says it and no other's changes; and the firing and the run's own fields, the two parts that changed, have the next number, which the record then has.
///
/// Where the attempt is not the newest attempt of a job that is open in `before`, has ended, is handed out already, or is not yet ready, as `at` is before its `ready_at` (worker §4), it returns `before` as it stood, with its number.
///
/// The function reads nothing but its arguments: the same arguments give the same record.
#[must_use]
pub fn record_handed_out(
    before: &Record,
    attempt: &AttemptKey,
    worker: Option<&Worker>,
    at: Instant,
) -> Record {
    let next = before.number.saturating_add(1);
    let mut after = before.clone();
    let open = &before.run.open;
    let Some(newest) = (after.firings.iter_mut()).find_map(|firing| {
        let job = job_key(&before.run.run, &firing.node, &firing.tag);
        let waits = newest(firing).is_some_and(|newest| {
            attempt_key(&job, newest.attempt) == *attempt
                && newest.ended_at.is_none()
                && newest.handed_out_at.is_none()
                && newest.ready_at <= at
        });
        (waits && is_open(open, &job)).then(|| {
            firing.changed = next;
            firing
        })
    }) else {
        return before.clone();
    };
    if let Some(newest) = (newest.work.as_mut()).and_then(|work| work.attempts.last_mut()) {
        newest.handed_out_at = Some(at);
        newest.worker = worker.cloned();
    }
    for entry in &mut after.run.open {
        if let Open::Job {
            node,
            tag,
            key: _,
            kind: _,
            handed_out: flag,
        } = entry
        {
            *flag = handed_out(&after.firings, node, tag);
        }
    }
    after.run.changed = next;
    after.number = next;
    after
}

/// Returns the newest attempt that `firing` holds, where it holds one.
fn newest(firing: &Firing) -> Option<&Attempt> {
    firing.work.as_ref()?.attempts.last()
}

/// Returns whether `open`, what a run waits for, holds the job `job`.
fn is_open(open: &[Open], job: &JobKey) -> bool {
    open.iter().any(|entry| match entry {
        Open::Job {
            node: _,
            tag: _,
            key,
            kind: _,
            handed_out: _,
        } => key == job,
        Open::Timer {
            node: _,
            tag: _,
            key: _,
            name: _,
            at: _,
        } => false,
    })
}
