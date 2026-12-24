// SPDX-License-Identifier: Apache-2.0
//! A worker's `take`: the attempts that may be handed it, each handed out with the run's record (local §4, worker §4), and the job that it is handed for each, with a trace made at its hand-out (worker §2).

use std::time::Duration;

use access::Space;
use kept_deployments::KeptDeployments;
use kept_live_runs::{HandOut, KeptLiveRuns, NotHandedOut, ReadyAttempt};
use kept_runs::KeptRuns;
use runner::{Clock, Unavailable};
use runs::record::Worker;
use runs::{Attempt, Instant, Job, RunId, TakeReply, WaitSeconds, Work};
use tokio::task::yield_now;

use crate::handle::Taking;
use crate::held::HeldTake;
use crate::refused::{Befell, Case};
use crate::stepping::Known;
use crate::task::Task;

impl<S, D, C> Task<S, D, C>
where
    S: KeptRuns + KeptLiveRuns,
    D: KeptDeployments,
    C: Clock,
{
    /// Answers a worker's `take` at `now`, as [`LocalRunner::take`](crate::LocalRunner::take) says, where its worker still waits: `until` is the end of its wait, none where the task has not read it before, and it is then `wait_seconds` from `now`. Where no attempt is handed it and its wait is not up, it is held.
    pub(crate) async fn take(&mut self, taking: Taking, until: Option<Instant>, now: Instant) {
        if taking.reply.is_closed() {
            return;
        }
        let until = until.unwrap_or_else(|| now.later_by(wait(&taking)));
        let body = &taking.body;
        let ready = (self.store)
            .ready_attempts(&taking.space, &body.kinds, now, body.max_jobs)
            .await;
        let ready = match ready {
            Ok(ready) => ready,
            Err(not_read) => {
                log::warn!(
                    "the attempts that may be handed out in the space {} are not read ({not_read:?})",
                    taking.space.as_str()
                );
                let _ = taking.reply.send(Err(Unavailable));
                return;
            }
        };
        let worker = Worker {
            name: body.name.clone(),
            build: body.build.clone(),
        };
        let mut jobs = Vec::new();
        for attempt in ready.attempts {
            if let Some(job) = self.hand_out(&taking.space, attempt, &worker, now).await {
                jobs.push(job);
            }
        }
        if jobs.is_empty() && now < until {
            self.held.push(HeldTake {
                taking,
                until,
                next: ready.next,
                opened: false,
            });
        } else {
            let _ = taking.reply.send(Ok(TakeReply { jobs }));
        }
    }

    /// Hands out `ready`, an attempt of `space`, to `worker` at `now`, in one transaction with the run's record (local §4), and returns the job that the worker is handed for it; none where the run is set aside, or the attempt is not handed out, which is then left out of the reply.
    async fn hand_out(
        &mut self,
        space: &Space,
        ready: ReadyAttempt,
        worker: &Worker,
        now: Instant,
    ) -> Option<Job> {
        let run = (space.clone(), ready.run);
        if self.aside.contains(&run) {
            return None;
        }
        let known = self.known(&run).await?;
        let (hand_out, after) =
            HandOut::new(&known.record, ready.attempt.key.clone(), Some(worker), now)?;
        let Some(trace) = trace() else {
            log::error!(
                "no trace is made for an attempt of the run {} of the space {}: the attempt is not handed out",
                run.1.0,
                space.as_str()
            );
            self.runs.put(run, known);
            return None;
        };
        match self.store.hand_out(space, &hand_out).await {
            Ok(()) => {}
            Err(NotHandedOut::Ended) => {
                self.befall(&run, Befell::Gone);
                return None;
            }
            Err(
                NotHandedOut::NotWaiting | NotHandedOut::OtherRecord | NotHandedOut::Unavailable,
            ) => {
                return None;
            }
            Err(NotHandedOut::Unreadable) => {
                self.befall(&run, Befell::Aside(Case::Unreadable));
                return None;
            }
        }
        self.waiters.moved(space, &run.1, after.number);
        let job = job(space, &run.1, &ready.attempt, now, trace);
        let steps = known.steps;
        self.runs.put(
            run,
            Known {
                record: after,
                steps,
            },
        );
        yield_now().await;
        Some(job)
    }
}

/// Returns how long `taking`'s worker waits for an attempt: its `wait_seconds`, or none where it gives none (API §6).
fn wait(taking: &Taking) -> Duration {
    let seconds = (taking.body.wait_seconds).map_or(0, WaitSeconds::seconds);
    Duration::from_secs(u64::from(seconds))
}

/// Returns the job that a worker is handed for `attempt`, an attempt of the run `run` of `space` handed out at `now` under `trace` (worker §2): the attempt as the step that asked for it wrote it, which names no connection, and a deadline `timeout_seconds` after `now` (worker §4).
fn job(space: &Space, run: &RunId, attempt: &Attempt, now: Instant, trace: String) -> Job {
    let timeout = Duration::from_secs(u64::from(attempt.timeout_seconds.get()));
    Job {
        key: attempt.job.clone(),
        attempt: attempt.attempt,
        space: space.clone(),
        work: Work::Effect {
            kind: attempt.kind.clone(),
            version: attempt.version.clone(),
            run: run.clone(),
            node: attempt.node.clone(),
            tag: attempt.tag.clone(),
            config: attempt.config.clone(),
            connection: None,
            secrets: attempt.secrets.clone(),
        },
        deadline: now.later_by(timeout),
        trace,
    }
}

/// Returns a trace made for one hand-out, as version `00` of the W3C's Trace Context writes it in `traceparent`: a trace's id of 16 random bytes and a parent's id of 8, each in lower-case hexadecimal, and the flags `00`, since this build records no span of the runner's own. None where the system gives no random bytes, or gives an id that is all zero, which the Trace Context refuses.
fn trace() -> Option<String> {
    let mut trace = [0_u8; 16];
    let mut parent = [0_u8; 8];
    getrandom::fill(&mut trace).ok()?;
    getrandom::fill(&mut parent).ok()?;
    let zero = |bytes: &[u8]| bytes.iter().all(|byte| *byte == 0);
    if zero(&trace) || zero(&parent) {
        return None;
    }
    Some(format!("00-{}-{}-00", hex(&trace), hex(&parent)))
}

/// Returns `bytes` in lower-case hexadecimal, two digits for each.
fn hex(bytes: &[u8]) -> String {
    (bytes.iter())
        .flat_map(|byte| [byte >> 4, byte & 0x0f])
        .filter_map(|digit| char::from_digit(u32::from(digit), 16))
        .collect()
}
