// SPDX-License-Identifier: Apache-2.0
//! The limits of the attempts that workers are handed (worker §4, local §4): the engine settles as failed each attempt that no worker ended by its first limit, as the store reads it, and the task waits for the next one.

use kept_deployments::KeptDeployments;
use kept_live_runs::{KeptLiveRuns, NotSettled};
use kept_runs::{KeptRuns, NotRead};
use runner::Clock;
use runs::{Instant, Occurrence, Settled};
use tokio::task::yield_now;

use crate::TRIED_AGAIN;
use crate::recording::number_at;
use crate::refused::{Befell, Case};
use crate::task::{Task, earliest};

impl<S, D, C> Task<S, D, C>
where
    S: KeptRuns + KeptLiveRuns,
    D: KeptDeployments,
    C: Clock,
{
    /// Returns whether a worker's call, or a message, at `now` is unavailable for the limits: where they are owed, they are read and settled again first, as [`Task::settle_limits`] says, and the call is unavailable where they are owed after that too. So one read that the store does not serve refuses no call that comes once the store serves again. Where none is owed, nothing is read. Each such call asks the store again for the record of each failure that is owed, one for each attempt whose limit came.
    pub(crate) async fn limits_stop(&mut self, now: Instant) -> bool {
        if self.limits_owed {
            self.settle_limits(now).await;
        }
        self.limits_owed
    }

    /// Settles as failed, at `now`, each attempt whose first limit came at or before it, in the order in which the store gives them, each recorded as its run's next occurrence at `now` (local §2, §4, §6), and learns the instant of the next limit. An attempt of a run that is set aside is left as it is. Where the store does not serve the read, or a failure's record, or cannot read back what it holds of the limits, the limits are owed, and are read again at the next call of a worker or the next message, as [`Task::limits_stop`] says, and at most [`TRIED_AGAIN`] later; where it is a failure's record, which the store may have kept, the attempt's run is read again too, as [`Task::befall`] says. That the store does not serve the read is said at `warn` as the limits come to be owed, and not again while they are. That the store cannot read back what it holds of the limits is a fault of what the store holds (local §7): it is said once at `error`, with no value in the line, and not again until a read of the limits answers, however often they are read.
    pub(crate) async fn settle_limits(&mut self, now: Instant) {
        let limits = match self.store.limits(now).await {
            Ok(limits) => limits,
            Err(not_read) => {
                match not_read {
                    NotRead::Unavailable => {
                        if !self.limits_owed {
                            log::warn!(
                                "the limits of the attempts of the store are not read ({not_read:?}): they are read again"
                            );
                        }
                    }
                    NotRead::Unreadable => {
                        if !self.limits_unreadable {
                            log::error!(
                                "the store cannot read back what it holds of the limits of the attempts: a `take`, a `settle`, a `beat` and a message are unavailable until what it holds is mended"
                            );
                        }
                        self.limits_unreadable = true;
                    }
                }
                self.limits_owed = true;
                self.next_limit = Some(now.later_by(TRIED_AGAIN));
                return;
            }
        };
        self.limits_owed = false;
        self.limits_unreadable = false;
        self.next_limit = limits.next;
        for kept in limits.passed {
            let run = (kept.space, kept.run);
            if self.aside.contains(&run) {
                continue;
            }
            let settled = Settled::Made(kept.first.limit.failure().made());
            let recorded = (self.store)
                .record_settled(&run.0, &run.1, &kept.key, &settled, now)
                .await;
            match recorded {
                Ok(number) => {
                    let occurrence = Occurrence::AttemptSettled {
                        key: kept.key,
                        settlement: settled,
                    };
                    self.recorded(run, number_at(number, now, occurrence));
                }
                Err(NotSettled::Unknown | NotSettled::Ended) => {}
                Err(NotSettled::Unavailable) => {
                    self.limits_owed = true;
                    let again = Some(now.later_by(TRIED_AGAIN));
                    self.next_limit = earliest(self.next_limit, again);
                    self.befall(&run, Befell::Unavailable);
                }
                Err(NotSettled::Unreadable) => self.befall(&run, Befell::Aside(Case::Unreadable)),
            }
            yield_now().await;
        }
    }
}
