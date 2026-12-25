// SPDX-License-Identifier: Apache-2.0
//! A worker's `take`: the attempts that may be handed it, each handed out with the run's record (local §4, worker §4), and the job that it is handed for each, with a trace made at its hand-out (worker §2).

use std::time::Duration;

use access::Space;
use kept_deployments::KeptDeployments;
use kept_live_runs::{HandOut, KeptLiveRuns, NotHandedOut, ReadyAttempt, deadline};
use kept_runs::KeptRuns;
use runner::{Clock, Unavailable};
use runs::record::Worker;
use runs::{Attempt, Instant, Job, MaxJobs, RunId, TakeReply, WaitSeconds, Work};
use tokio::task::yield_now;

use crate::handle::{NotAnswered, Taking};
use crate::held::HeldTake;
use crate::refused::{Befell, Case};
use crate::stepping::Known;
use crate::task::{Task, earliest};

impl<S, D, C> Task<S, D, C>
where
    S: KeptRuns + KeptLiveRuns,
    D: KeptDeployments,
    C: Clock,
{
    /// Answers a worker's `take` at `now`, as [`LocalRunner::take`](crate::LocalRunner::take) says, where its worker still waits: `until` is the end of its wait, none where the task has not read it before, and it is then `wait_seconds` from `now`. Where no attempt is handed it and its wait is not up, it is held; where none is handed it because the store did not serve the read of the ready attempts or a hand-out, or cannot read back what it holds of the ready attempts, or the limits are owed, it is not answered, as [`LocalRunner::take`](crate::LocalRunner::take) says.
    ///
    /// The store is asked for the ready attempts of the runs of the space that are not set aside. Where a hand-out sets a run aside and fewer jobs are handed out than were asked for, while the store gave as many attempts as it was asked for, the store is asked again for the rest, leaving that run out too. Each such ask follows one that set at least one more run aside, and the runs of a space are finite, so the asking ends.
    pub(crate) async fn take(&mut self, taking: Taking, until: Option<Instant>, now: Instant) {
        if taking.reply.is_closed() {
            return;
        }
        if let Some(owed) = self.limits_owed {
            let _ = taking.reply.send(Err(owed));
            return;
        }
        let until = until.unwrap_or_else(|| now.later_by(wait(&taking)));
        let body = &taking.body;
        let worker = Worker {
            name: body.name.clone(),
            build: body.build.clone(),
        };
        let (mut jobs, mut unanswered, mut next) = (Vec::new(), None, None);
        while let Some(at_most) = MaxJobs::new(body.max_jobs.jobs().saturating_sub(count(&jobs))) {
            let leaving_out = self.set_aside_in(&taking.space);
            let ready = (self.store)
                .ready_attempts(&taking.space, &body.kinds, now, at_most, &leaving_out)
                .await;
            let ready = match ready {
                Ok(ready) => ready,
                Err(not_read) => {
                    log::warn!(
                        "the attempts that may be handed out in the space {} are not read ({not_read:?})",
                        taking.space.as_str()
                    );
                    unanswered = Some(NotAnswered::unread(not_read));
                    break;
                }
            };
            next = ready.next;
            let (set_aside, full) = (self.aside.len(), ready.attempts.len() == count_of(at_most));
            for attempt in ready.attempts {
                match self.hand_out(&taking.space, attempt, &worker, now).await {
                    Ok(Some(job)) => jobs.push(job),
                    Ok(None) => {}
                    Err(Unavailable) => unanswered = Some(NotAnswered::Unavailable),
                }
            }
            if !(full && self.aside.len() > set_aside) {
                break;
            }
        }
        if let (true, Some(refusal)) = (jobs.is_empty(), unanswered) {
            let _ = taking.reply.send(Err(refusal));
        } else if jobs.is_empty() && now < until {
            self.held.push(HeldTake {
                taking,
                until,
                next,
                opened: false,
            });
        } else {
            let _ = taking.reply.send(Ok(TakeReply { jobs }));
        }
    }

    /// Returns the runs of `space` that are set aside.
    fn set_aside_in(&self, space: &Space) -> Vec<RunId> {
        (self.aside.iter())
            .filter(|(held, _)| held == space)
            .map(|(_, run)| run.clone())
            .collect()
    }

    /// Hands out `ready`, an attempt of `space`, to `worker` at `now`, in one transaction with the run's record (local §4), and returns the job that the worker is handed for it; none where the run is set aside, or the attempt is not handed out, which is then left out of the reply. Where the run's record does not hold the attempt as waiting to be handed out, the run is set aside (local §7). Once it is handed out, the next limit is no later than its first.
    ///
    /// # Errors
    ///
    /// [`Unavailable`] where the store did not serve the hand-out, or the read of the run's record that it makes, which is then left out of the reply too.
    async fn hand_out(
        &mut self,
        space: &Space,
        ready: ReadyAttempt,
        worker: &Worker,
        now: Instant,
    ) -> Result<Option<Job>, Unavailable> {
        let run = (space.clone(), ready.run);
        if self.aside.contains(&run) {
            return Ok(None);
        }
        let Some(known) = self.known(&run).await? else {
            return Ok(None);
        };
        let Some((hand_out, after)) =
            HandOut::new(&known.record, &ready.attempt, Some(worker), now)
        else {
            self.befall(&run, Befell::Aside(Case::NotItsAttempts));
            return Ok(None);
        };
        let Some(trace) = trace() else {
            log::error!(
                "no trace is made for an attempt of the run {} of the space {}: the attempt is not handed out",
                run.1.0,
                space.as_str()
            );
            self.runs.put(run, known);
            return Ok(None);
        };
        match self.store.hand_out(space, &hand_out).await {
            Ok(()) => {}
            Err(NotHandedOut::Ended) => {
                self.befall(&run, Befell::Gone);
                return Ok(None);
            }
            Err(NotHandedOut::NotWaiting | NotHandedOut::OtherRecord) => return Ok(None),
            Err(NotHandedOut::Unavailable) => {
                log::warn!(
                    "the store did not serve the hand-out of an attempt of the run {} of the space {}: it is left out of the reply",
                    run.1.0,
                    space.as_str()
                );
                return Err(Unavailable);
            }
            Err(NotHandedOut::Unreadable) => {
                self.befall(&run, Befell::Aside(Case::Unreadable));
                return Ok(None);
            }
        }
        self.waiters.written(space, &run.1, after.number);
        self.next_limit = earliest(self.next_limit, Some(hand_out.first_limit().at));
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
        Ok(Some(job))
    }
}

/// Returns how many jobs `jobs` holds, as a count of jobs, which is at most [`MaxJobs::MOST`]'s.
fn count(jobs: &[Job]) -> u8 {
    u8::try_from(jobs.len()).unwrap_or(u8::MAX)
}

/// Returns how many attempts `at_most` asks for.
fn count_of(at_most: MaxJobs) -> usize {
    usize::from(at_most.jobs())
}

/// Returns how long `taking`'s worker waits for an attempt: its `wait_seconds`, or none where it gives none (API §6).
fn wait(taking: &Taking) -> Duration {
    (taking.body.wait_seconds)
        .unwrap_or(WaitSeconds::ZERO)
        .duration()
}

/// Returns the job that a worker is handed for `attempt`, an attempt of the run `run` of `space` handed out at `now` under `trace` (worker §2): the attempt as the step that asked for it wrote it, which names no connection, and a deadline at its hand-out's instant and its `timeout_seconds` after it, as the store counts it ([`deadline`]) (worker §4).
fn job(space: &Space, run: &RunId, attempt: &Attempt, now: Instant, trace: String) -> Job {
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
        deadline: deadline(now, attempt.timeout_seconds),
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
pub(crate) fn hex(bytes: &[u8]) -> String {
    (bytes.iter())
        .flat_map(|byte| [byte >> 4, byte & 0x0f])
        .filter_map(|digit| char::from_digit(u32::from(digit), 16))
        .collect()
}
