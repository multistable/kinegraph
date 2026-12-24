// SPDX-License-Identifier: Apache-2.0
//! What the task records as a run's next occurrence: a worker's settlement, and a timer's firing (local §2, §4).

use std::num::NonZeroU64;

use access::Space;
use kept_deployments::KeptDeployments;
use kept_live_runs::{KeptLiveRuns, NotFired, NotSettled, Recorded};
use kept_runs::KeptRuns;
use machine::attempt_key;
use runner::{Clock, Unavailable};
use runs::{AttemptKey, Instant, Occurrence, SettleReply, Settled, Settlement};
use tokio::task::yield_now;

use crate::TRIED_AGAIN;
use crate::handle::Settling;
use crate::refused::{Befell, Case};
use crate::stepping::Known;
use crate::task::{RunOf, Task, earliest};

impl<S, D, C> Task<S, D, C>
where
    S: KeptRuns + KeptLiveRuns,
    D: KeptDeployments,
    C: Clock,
{
    /// Answers a worker's `settle`, as [`LocalRunner::settle`](crate::LocalRunner::settle) says, at `now`.
    pub(crate) async fn settle(&mut self, settling: Settling, now: Instant) {
        let Settling { space, body, reply } = settling;
        let key = attempt_key(&body.key, body.attempt);
        let answer = self.settled(&space, key, body.settlement, now).await;
        let _ = reply.send(answer);
    }

    /// Records `settlement`, a worker's, of the attempt `key` of `space` at `now`, and returns the verdict.
    async fn settled(
        &mut self,
        space: &Space,
        key: AttemptKey,
        settlement: Settlement,
        now: Instant,
    ) -> Result<SettleReply, Unavailable> {
        let kept = match self.store.attempt(space, &key).await {
            Ok(Some(kept)) => kept,
            Ok(None) => return Ok(SettleReply::Unknown),
            Err(not_read) => {
                log::warn!(
                    "the store does not read back an attempt of the space {} ({not_read:?}): its settlement is not recorded",
                    space.as_str()
                );
                return Err(Unavailable);
            }
        };
        let run = (space.clone(), kept.run);
        let settled = Settled::Given(settlement);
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
                Ok(SettleReply::Accepted)
            }
            Err(NotSettled::Unknown) => Ok(SettleReply::Unknown),
            Err(NotSettled::Ended) => Ok(SettleReply::Ended),
            Err(NotSettled::Unavailable) => Err(Unavailable),
            Err(NotSettled::Unreadable) => {
                self.befall(&run, Befell::Aside(Case::Unreadable));
                Err(Unavailable)
            }
        }
    }

    /// Fires each timer whose instant came by `now`, in the order of their instants (local §2, §6), each recorded as its run's next occurrence at `now`, and learns the instant of the next. Where the store does not serve the read, or a timer's firing, the timers are read again at most [`TRIED_AGAIN`] later.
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
                }
                Err(NotFired::Unreadable) => self.befall(&run, Befell::Aside(Case::Unreadable)),
            }
            yield_now().await;
        }
    }
}

impl<S, D, C> Task<S, D, C> {
    /// Takes `recorded`, an occurrence that the task recorded for `run`, into what it holds of the run, where it holds what a step needs, and puts the run in the queue.
    fn recorded(&mut self, run: RunOf, recorded: Recorded) {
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
fn number_at(number: NonZeroU64, at: Instant, occurrence: Occurrence) -> Recorded {
    Recorded {
        number,
        at,
        occurrence,
    }
}
