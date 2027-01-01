// SPDX-License-Identifier: Apache-2.0
//! What the task records as a run's next occurrence, a worker's settlement once the machine has judged it and a timer's firing, and what it writes of a worker's `beat` (local §2, §4).

use std::num::NonZeroU64;

use access::Space;
use kept_deployments::KeptDeployments;
use kept_live_runs::{KeptLiveRuns, NotBeaten, NotFired, NotSettled, Recorded};
use kept_runs::{KeptRuns, NotRead};
use machine::attempt_key;
use runner::{Clock, NotAnswered};
use runs::{
    AttemptKey, BeatReply, BeatVerdict, Instant, Occurrence, SettleReply, Settled, Settlement,
};
use tokio::task::yield_now;

use crate::TRIED_AGAIN;
use crate::handle::{Beating, Settling};
use crate::refused::{Befell, Case, unchecked};
use crate::stepping::Known;
use crate::task::{RunOf, Task, earliest};

impl<S, D, C> Task<S, D, C>
where
    S: KeptRuns + KeptLiveRuns,
    D: KeptDeployments,
    C: Clock,
{
    /// Answers a worker's `settle`, as [`LocalRunner::settle`](crate::LocalRunner::settle) says, at `now`. A settlement whose attempt the store cannot read back is said at `error`, as a beat's is, at each such settle, naming the space, the SHA-256 of the attempt's key and the case, and sets no run aside, since the store names none.
    pub(crate) async fn settle(&mut self, settling: Settling, now: Instant) {
        let Settling { space, body, reply } = settling;
        let key = attempt_key(&body.key, body.attempt);
        let answer = self.settled(&space, key, body.settlement, now).await;
        let _ = reply.send(answer);
    }

    /// Records `settlement`, a worker's, of the attempt `key` of `space` at `now`, as the machine judges it, and returns the verdict, in the steps that [`LocalRunner::settle`](crate::LocalRunner::settle) says: it is unavailable where the limits stop it, as [`Task::limits_stop`] says; the attempt is read, and not answered where its run is set aside, with nothing recorded, since no limit of such a run is settled; it is found handed out and not ended, the settlement is judged against its run's revision's checked graph, and what that gives is recorded in one transaction. Where the store does not serve that record, which it may have kept, the run is read again, as [`Task::befall`] says.
    async fn settled(
        &mut self,
        space: &Space,
        key: AttemptKey,
        settlement: Settlement,
        now: Instant,
    ) -> Result<SettleReply, NotAnswered> {
        if self.limits_stop(now).await {
            return Err(NotAnswered::Unavailable);
        }
        let kept = match self.store.attempt(space, &key).await {
            Ok(Some(kept)) => kept,
            Ok(None) => return Ok(SettleReply::Unknown),
            Err(NotRead::Unavailable) => {
                log::warn!(
                    "the store did not serve the read of an attempt of the space {}: its settlement is not recorded",
                    space.as_str()
                );
                return Err(NotAnswered::Unavailable);
            }
            Err(NotRead::Unreadable) => {
                log::error!(
                    "a settlement of the attempt {} of the space {} is not recorded: the store cannot read back what it holds of the attempt",
                    runs::hashed(&key.0),
                    space.as_str()
                );
                return Err(NotAnswered::Unreadable);
            }
        };
        let run = (space.clone(), kept.run);
        if self.aside.contains(&run) {
            return Err(NotAnswered::Unreadable);
        }
        if kept.handed_out_at.is_none() {
            return Ok(SettleReply::Unknown);
        }
        let (false, Some(attempt)) = (kept.ended, kept.attempt) else {
            return Ok(SettleReply::Ended);
        };
        let Some(known) = (self.known(&run).await).map_err(|_| NotAnswered::Unavailable)? else {
            return if self.aside.contains(&run) {
                Err(NotAnswered::Unreadable)
            } else {
                Ok(SettleReply::Ended)
            };
        };
        let (workflow, revision) = (&known.record.run.workflow, &known.record.run.revision);
        let graph = (self.graphs)
            .graph(&*self.deployments, space, workflow, revision)
            .await;
        let graph = match graph {
            Ok(graph) => graph,
            Err(not_checked) => {
                return Err(self.unanswered(&run, unchecked(revision, not_checked)));
            }
        };
        self.runs.put(run.clone(), known);
        let settled = machine::settled(&graph, &attempt, settlement);
        let reply = match &settled {
            Settled::Given(_) => SettleReply::Accepted,
            // The machine makes a failure only of a settlement that did not pass, as `result.violated` or `failure.violated`, whose violation `Made::new` holds: so each made failure here gives one, and the settle that the types still allow, of one that gives none, is answered as unreadable.
            Settled::Made(made) => {
                SettleReply::Violated(made.violation().ok_or(NotAnswered::Unreadable)?)
            }
            // No worker settles with nothing, and the machine makes no such settlement of one that a worker gave.
            Settled::Nothing => return Err(NotAnswered::Unreadable),
        };
        match (self.store)
            .record_settled(space, &run.1, &key, &settled, now)
            .await
        {
            Ok(number) => {
                let occurrence = Occurrence::AttemptSettled {
                    key,
                    settlement: settled,
                };
                self.recorded(run, number_at(number, now, occurrence));
                Ok(reply)
            }
            Err(NotSettled::Unknown) => Ok(SettleReply::Unknown),
            Err(NotSettled::Ended) => Ok(SettleReply::Ended),
            Err(NotSettled::Unavailable) => Err(self.unanswered(&run, Befell::Unavailable)),
            Err(NotSettled::Unreadable) => {
                Err(self.unanswered(&run, Befell::Aside(Case::Unreadable)))
            }
        }
    }

    /// Answers what befell `run` at a call of it that stops where the store or the deployments did not serve it, or where it sets the run aside, as [`Task::befall`] says, and returns how the call is answered: unreadable where the run is set aside, and else unavailable.
    pub(crate) fn unanswered(&mut self, run: &RunOf, befell: Befell) -> NotAnswered {
        self.befall(run, befell);
        if self.aside.contains(run) {
            NotAnswered::Unreadable
        } else {
            NotAnswered::Unavailable
        }
    }

    /// Answers a worker's `beat`, as [`LocalRunner::beat`](crate::LocalRunner::beat) says, at `now`: the store writes the beat, and the limits that came by `now` are settled already, or it is unavailable where the limits stop it, as [`Task::limits_stop`] says. A beat whose attempt the store cannot read back is said at `error` at each such beat, naming the space, the SHA-256 of the attempt's key and the case, and sets no run aside, since the store names none.
    pub(crate) async fn beat(&mut self, beating: Beating, now: Instant) {
        let Beating { space, body, reply } = beating;
        let answer = if self.limits_stop(now).await {
            Err(NotAnswered::Unavailable)
        } else {
            let key = attempt_key(&body.key, body.attempt);
            match self.store.beat(&space, &key, now).await {
                Ok(()) => Ok(BeatVerdict::GoOn),
                Err(NotBeaten::Unknown) => Ok(BeatVerdict::Unknown),
                Err(NotBeaten::Ended) => Ok(BeatVerdict::Stop),
                Err(NotBeaten::Unavailable) => {
                    log::warn!(
                        "the store did not serve a beat of an attempt of the space {}: it is not known whether the beat is written",
                        space.as_str()
                    );
                    Err(NotAnswered::Unavailable)
                }
                Err(NotBeaten::Unreadable) => {
                    log::error!(
                        "a beat of the attempt {} of the space {} is not written: the store cannot read back what it holds of the attempt",
                        runs::hashed(&key.0),
                        space.as_str()
                    );
                    Err(NotAnswered::Unreadable)
                }
            }
        };
        let _ = reply.send(answer.map(|verdict| BeatReply { verdict }));
    }

    /// Fires each timer whose instant came by `now`, in the order of their instants (local §2, §6), each recorded as its run's next occurrence at `now`, and learns the instant of the next. Where the store does not serve the read, or a timer's firing, the timers are read again at most [`TRIED_AGAIN`] later; where it is a firing, which the store may have kept, the timer's run is read again too, as [`Task::befall`] says.
    pub(crate) async fn fire(&mut self, now: Instant) {
        let timers = match self.store.timers(now).await {
            Ok(timers) => timers,
            Err(not_read) => {
                log::warn!(
                    "the timers of the store are not read ({not_read:?}): they are read again"
                );
                self.next_timer = Some(now.later_by(TRIED_AGAIN));
                return;
            }
        };
        self.next_timer = timers.next;
        for timer in timers.came {
            let run = (timer.space, timer.run);
            if self.aside.contains(&run) {
                continue;
            }
            let fired = (self.store)
                .record_fired(&run.0, &run.1, &timer.key, now)
                .await;
            match fired {
                Ok(number) => {
                    let occurrence = Occurrence::TimerFired { key: timer.key };
                    self.recorded(run, number_at(number, now, occurrence));
                }
                Err(NotFired::Ended) => self.befall(&run, Befell::Gone),
                Err(NotFired::NotSet) => {}
                Err(NotFired::Unavailable) => {
                    let again = Some(now.later_by(TRIED_AGAIN));
                    self.next_timer = earliest(self.next_timer, again);
                    self.befall(&run, Befell::Unavailable);
                }
                Err(NotFired::Unreadable) => self.befall(&run, Befell::Aside(Case::Unreadable)),
            }
            yield_now().await;
        }
    }
}

impl<S, D, C> Task<S, D, C> {
    /// Takes `recorded`, an occurrence that the task recorded for `run`, into what it holds of the run, where it holds what a step needs, and puts the run in the queue.
    pub(crate) fn recorded(&mut self, run: RunOf, recorded: Recorded) {
        if let Some(Known {
            record: _,
            steps: Some(steps),
        }) = self.runs.peek_mut(&run)
        {
            steps.untaken.push_back(recorded);
        }
        self.queue(run);
    }
}

/// Returns the occurrence `occurrence`, recorded as number `number` at `at`.
pub(crate) fn number_at(number: NonZeroU64, at: Instant, occurrence: Occurrence) -> Recorded {
    Recorded {
        number,
        at,
        occurrence,
    }
}
