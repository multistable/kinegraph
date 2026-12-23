// SPDX-License-Identifier: Apache-2.0
//! The run's own fields as a record holds them (record §2.1), with what the run waits for (record §2.6).

use std::num::NonZeroU64;

use check::Graph;
use graphs::KindAndVersion;
use runs::record::{Firing, Open, Run, Status, WrittenBy};
use runs::{Command, Ended, Instant};

use super::{Seen, stamped};
use crate::Step;

/// Returns the run's own fields after `step`, made at `now`, as the write numbered `next` holds them, of the run whose fields were `before`, or of one that had none where `before` is none.
///
/// What the state holds of the run comes from the state, and what the runner saw from `seen`. A job is handed out where the newest attempt that `firings`, the firings after the step, hold of its firing was handed out and has not ended. Its status is `running` until the step that asks `finish`, which gives how the run ended, `completed`, `failed` or `cancelled`, with `now` as its end; after that it stays as it stood, since nothing is open after a run's end and no step asks `finish` again (machine §5.10).
pub(super) fn written(
    before: Option<&Run>,
    graph: &Graph,
    firings: &[Firing],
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
        (None, Some(before)) => before.status.clone(),
        (None, None) => Status::Running,
    };
    let jobs = state.jobs.iter().filter_map(|(key, job)| {
        let node = graph.node(&job.firing.node)?;
        Some(Open::Job {
            node: job.firing.node.clone(),
            tag: job.firing.tag.clone(),
            key: key.clone(),
            kind: KindAndVersion::of(node.kind(), node.version()),
            handed_out: firings.iter().any(|firing| {
                firing.node == job.firing.node
                    && firing.tag == job.firing.tag
                    && (firing.work.as_ref())
                        .and_then(|work| work.attempts.last())
                        .is_some_and(|newest| {
                            newest.handed_out_at.is_some() && newest.ended_at.is_none()
                        })
            }),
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
        edition: state.edition,
        status,
        written_by: WrittenBy::Machine,
        trigger: state.trigger.clone(),
        started_by: seen.started_by.clone(),
        key: seen.key.clone(),
        input: state.input.clone(),
        started_at: state.started_at,
        open: jobs.chain(timers).collect(),
        changed: next,
    };
    stamped(run, before, next)
}
