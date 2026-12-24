// SPDX-License-Identifier: Apache-2.0
//! Each firing as a record holds it (record §2.2), with the attempts at its work (record §2.3).

use std::collections::BTreeMap;
use std::num::NonZeroU64;

use check::Graph;
use graphs::Name;
use runs::record::{Attempt, Firing, OutsideWork, Phase};
use runs::{Command, Failure, Instant, Occurrence, Reached, Settled, Settlement, Tag, Taken};

use super::stamped;
use crate::attempts::{Judged, effect_of, judged};
use crate::{Step, attempt_key, job_key};

/// Returns every firing after `step`, made at `now` from `occurrence`, as the write numbered `next` holds them, by its node and then its tag as the state holds them, of the run whose firings were `before`.
///
/// Each firing's phase is the state's, with the instants that the record keeps: a firing that starts in a step started at its `now`, and one that settles in a step settled at its `now`, which the firing keeps after. A firing that both started and settled in one step started and settled at the same instant.
///
/// A firing's work is written once its job opens, from the configuration and the secrets that the `run` of its first attempt carries, and kept after the job closes. Each `run` that the step asks for adds its attempt, ready from the instant before which the `run` says it must not start, and not handed out. An attempt keeps the worker that it was handed out to, and the instant at which it was, from the record before, since no step writes them (record §1). An `attempt_settled` that the step took, as the state's taken ids say, ends the newest attempt at `now` where it is that attempt's and the attempt has not ended, with the failure that the step made of its settlement: none for a result that passes, the worker's failure where it passes what the kind states, the engine's where what the worker gave does not pass, and the failure that the engine made where it made one. One that the step did not take ends nothing: a settlement that arrives after its firing was cancelled changes no state, so it changes no record either. A firing that fails before its first attempt, as one whose configuration fails does, has no work: no job was opened for it.
pub(super) fn written(
    before: &[Firing],
    graph: &Graph,
    occurrence: &Occurrence,
    step: &Step,
    now: Instant,
    next: NonZeroU64,
) -> Vec<Firing> {
    let before: BTreeMap<(&Name, &Tag), &Firing> = (before.iter())
        .map(|firing| ((&firing.node, &firing.tag), firing))
        .collect();
    let state = &step.state;
    (state.firings.iter())
        .map(|(key, reached)| {
            let was = before.get(&(&key.node, &key.tag)).copied();
            let work = work(
                was.and_then(|was| was.work.clone()),
                key,
                graph,
                occurrence,
                step,
                now,
            );
            let firing = Firing {
                node: key.node.clone(),
                tag: key.tag.clone(),
                phase: phase(reached, was.map(|was| &was.phase), now),
                work,
                changed: next,
            };
            stamped(firing, was, next)
        })
        .collect()
}

/// Returns the work of the firing `firing` after `step`, made at `now` from `occurrence`, where the record before held `work` of it: the attempt whose settlement the step took ended, and each attempt that it asks `run` for added, the first with the configuration and the secrets that its `run` carries.
fn work(
    mut work: Option<OutsideWork>,
    firing: &runs::Firing,
    graph: &Graph,
    occurrence: &Occurrence,
    step: &Step,
    now: Instant,
) -> Option<OutsideWork> {
    if let (
        Some(work),
        Occurrence::AttemptSettled {
            key: settled,
            settlement,
        },
    ) = (work.as_mut(), occurrence)
        && (step.state.taken).contains(&Taken::AttemptSettled {
            key: settled.clone(),
        })
    {
        let job = job_key(&step.state.run, &firing.node, &firing.tag);
        if let Some(newest) = work.attempts.last_mut().filter(|newest| {
            newest.ended_at.is_none() && attempt_key(&job, newest.attempt) == *settled
        }) {
            newest.ended_at = Some(now);
            newest.failure = failure(graph, &firing.node, settlement);
        }
    }
    for command in &step.commands {
        let asked = match command {
            Command::Run(attempt) if attempt.node == firing.node && attempt.tag == firing.tag => {
                attempt
            }
            Command::Run(_)
            | Command::SetTimer { key: _, at: _ }
            | Command::Finish { key: _, ended: _ } => continue,
        };
        (work.get_or_insert_with(|| OutsideWork {
            config: asked.config.clone(),
            secrets: asked.secrets.clone(),
            attempts: Vec::new(),
        }))
        .attempts
        .push(Attempt {
            attempt: asked.attempt,
            worker: None,
            ready_at: asked.not_before,
            handed_out_at: None,
            ended_at: None,
            failure: None,
        });
    }
    work
}

/// Returns the phase that the record holds of a firing that has reached `reached`, at a step made at `now`, where it held `before` at the write before, or none.
///
/// A firing keeps the instant at which it started, and the one at which it settled, from the record before; one that the record before did not hold as started, or as settled, did so at `now`. A firing that is cancelled says when it started only where it had (foundations §2.4): where the record before held it started.
fn phase(reached: &Reached, before: Option<&Phase>, now: Instant) -> Phase {
    let started = match before {
        Some(
            Phase::Running { started_at }
            | Phase::Succeeded {
                ports: _,
                started_at,
                ended_at: _,
            }
            | Phase::Failed {
                error: _,
                started_at,
                ended_at: _,
            },
        ) => Some(*started_at),
        Some(Phase::Cancelled {
            started_at,
            ended_at: _,
        }) => *started_at,
        Some(Phase::Pending | Phase::Skipped | Phase::UpstreamFailed) | None => None,
    };
    let ended_at = match before {
        Some(
            Phase::Succeeded {
                ports: _,
                started_at: _,
                ended_at,
            }
            | Phase::Failed {
                error: _,
                started_at: _,
                ended_at,
            }
            | Phase::Cancelled {
                started_at: _,
                ended_at,
            },
        ) => *ended_at,
        Some(
            Phase::Pending
            | Phase::Running { started_at: _ }
            | Phase::Skipped
            | Phase::UpstreamFailed,
        )
        | None => now,
    };
    let started_at = started.unwrap_or(now);
    match reached {
        Reached::Pending => Phase::Pending,
        Reached::Running => Phase::Running { started_at },
        Reached::Succeeded { ports } => Phase::Succeeded {
            ports: ports.clone(),
            started_at,
            ended_at,
        },
        Reached::Failed { error } => Phase::Failed {
            error: error.clone(),
            started_at,
            ended_at,
        },
        Reached::Skipped => Phase::Skipped,
        Reached::UpstreamFailed => Phase::UpstreamFailed,
        Reached::Cancelled => Phase::Cancelled {
            started_at: started,
            ended_at,
        },
    }
}

/// Returns the failure that a step makes of `settled` of an attempt at the work of the node `node` of `graph`, as it judges the settlement (machine §5.3, errors §4): none for a result that passes, the failure itself where it passes what the kind states or where the engine made it, and the engine's where what was given does not pass. A node that is no effect's has no job, so it has no attempt; its settlement is written as it came.
fn failure(graph: &Graph, node: &Name, settled: &Settled) -> Option<Failure> {
    let Some((_, effect)) = effect_of(graph, node) else {
        return match settled {
            Settled::Given(Settlement::Result(_)) => None,
            Settled::Given(Settlement::Failure(failure)) => Some(failure.clone()),
            Settled::Made(made) => Some(made.failure().clone()),
        };
    };
    match judged(effect, settled) {
        Judged::Passed(_) => None,
        Judged::Failed(failed) => Some(Failure {
            error: failed.error,
            retryable: failed.retryable,
            retry_after_seconds: failed.named,
        }),
    }
}
