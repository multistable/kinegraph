// SPDX-License-Identifier: Apache-2.0
//! The run's own fields as a record holds them (record §2.1), with what the run waits for (record §2.6).

use std::num::NonZeroU64;

use check::Graph;
use graphs::{Digest, KindAndVersion};
use runs::record::{Open, Run, Status, WrittenBy};
use runs::{Command, Ended, Instant, Occurrence};

use super::{Seen, stamped};
use crate::Step;

/// Returns the run's own fields after `step`, made at `now`, as the write numbered `next` holds them, of the run whose fields were `before`, or of one that had none where `before` is none.
///
/// What the state holds of the run comes from the state, and what the runner saw from `seen`. Its status is `running` from the run's first step, which ends a `pending` record's wait, until the step that asks `finish`, which gives how the run ended, `completed`, `failed` or `cancelled`, with `now` as its end; after that it stays as it stood, since nothing is open after a run's end and no step asks `finish` again (machine §5.10).
pub(super) fn written(
    before: Option<&Run>,
    graph: &Graph,
    step: &Step,
    now: Instant,
    seen: &Seen,
    next: NonZeroU64,
) -> Run {
    let state = &step.state;
    let ended = step.commands.iter().find_map(|command| match command {
        Command::Finish { key: _, ended } => Some(ended),
        Command::Run(_) | Command::SetTimer { key: _, at: _ } => None,
    });
    let status = match (ended, before) {
        (Some(Ended::Completed { output }), _) => Status::Completed {
            output: output.clone(),
            ended_at: now,
        },
        (Some(Ended::Failed { error }), _) => Status::Failed {
            error: error.clone(),
            ended_at: now,
        },
        (Some(Ended::Cancelled), _) => Status::Cancelled { ended_at: now },
        (None, Some(before)) => went_on(&before.status),
        (None, None) => Status::Running,
    };
    let jobs = state.jobs.iter().filter_map(|(key, job)| {
        let node = graph.node(&job.firing.node)?;
        Some(Open::Job {
            node: job.firing.node.clone(),
            tag: job.firing.tag.clone(),
            key: key.clone(),
            kind: KindAndVersion::of(node.kind(), node.version()),
            handed_out: seen.handed_out.contains(key),
        })
    });
    let timers = state.timers.iter().map(|(key, timer)| Open::Timer {
        node: timer.firing.node.clone(),
        tag: timer.firing.tag.clone(),
        key: key.clone(),
        name: timer.name,
        at: timer.at,
    });
    let run = Run {
        run: state.run.clone(),
        workflow: seen.workflow.clone(),
        revision: state.revision.clone(),
        edition: Some(state.edition),
        status,
        written_by: WrittenBy::Machine,
        trigger: state.trigger.clone(),
        started_by: seen.started_by.clone(),
        key: seen.key.clone(),
        labels: seen.labels.clone(),
        input: state.input.clone(),
        started_at: state.started_at,
        open: jobs.chain(timers).collect(),
        changed: next,
    };
    stamped(run, before, next)
}

/// Returns the status that a step which asks no `finish` leaves of the status `before`: `running` after `pending`, since the step that takes `started` starts the run, and else `before` as it stood.
fn went_on(before: &Status) -> Status {
    match before {
        Status::Pending => Status::Running,
        Status::Running
        | Status::Completed {
            output: _,
            ended_at: _,
        }
        | Status::Failed {
            error: _,
            ended_at: _,
        }
        | Status::Cancelled { ended_at: _ } => before.clone(),
    }
}

/// Returns the run's own fields as a start writes them, before the run's first step, as the write numbered 1 holds them: of the run that `started` starts at `now` from the revision that `revision` names, `pending`, with no edition, waiting for nothing, with what the runner saw from `seen`. None where `started` is no start.
pub(super) fn pending(
    revision: &Digest,
    started: &Occurrence,
    now: Instant,
    seen: &Seen,
) -> Option<Run> {
    let Occurrence::Started {
        run,
        trigger,
        event: _,
        input,
        space: _,
    } = started
    else {
        return None;
    };
    Some(Run {
        run: run.clone(),
        workflow: seen.workflow.clone(),
        revision: revision.clone(),
        edition: None,
        status: Status::Pending,
        written_by: WrittenBy::Machine,
        trigger: trigger.clone(),
        started_by: seen.started_by.clone(),
        key: seen.key.clone(),
        labels: seen.labels.clone(),
        input: input.clone(),
        started_at: now,
        open: Vec::new(),
        changed: NonZeroU64::MIN,
    })
}
