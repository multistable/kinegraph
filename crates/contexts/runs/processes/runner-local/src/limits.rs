// SPDX-License-Identifier: Apache-2.0
//! The limits of the attempts that workers are handed (worker §4, local §4): the engine settles as failed each attempt that no worker ended by its first limit, as the store reads it, and the task waits for the next one.

use kept_deployments::KeptDeployments;
use kept_live_runs::{KeptLiveRuns, Limit, NotRead, NotSettled};
use kept_runs::KeptRuns;
use runner::Clock;
use runs::{Error, Failure, Instant, Made, Occurrence, Settled};
use tokio::task::yield_now;

use crate::TRIED_AGAIN;
use crate::handle::NotAnswered;
use crate::recording::number_at;
use crate::refused::{Befell, Case};
use crate::task::{Task, earliest};

impl<S, D, C> Task<S, D, C>
where
    S: KeptRuns + KeptLiveRuns,
    D: KeptDeployments,
    C: Clock,
{
    /// Settles as failed, at `now`, each attempt whose first limit came at or before it, in the order in which the store gives them, each recorded as its run's next occurrence at `now` (local §2, §4, §6), and learns the instant of the next limit. An attempt of a run that is set aside is left as it is. Where the store does not serve the read, or a failure's record, or cannot read back what it holds of the limits, the limits are read again at most [`TRIED_AGAIN`] later, and until then the limits are owed, answered as the read or the record that failed was. The last is a fault of what the store holds (local §7): it is said once at `error`, with no value in the line, and not again until a read of the limits answers.
    pub(crate) async fn settle_limits(&mut self, now: Instant) {
        let limits = match self.store.limits(now).await {
            Ok(limits) => limits,
            Err(not_read) => {
                match not_read {
                    NotRead::Unavailable => {
                        log::warn!(
                            "the limits of the attempts of the store are not read ({not_read:?}): they are read again"
                        );
                        self.limits_owed = Some(NotAnswered::Unavailable);
                    }
                    NotRead::Unreadable => {
                        if !self.limits_unreadable {
                            log::error!(
                                "the store cannot read back what it holds of the limits of the attempts: a `take`, a `settle` and a `beat` are unreadable until what it holds is mended"
                            );
                        }
                        self.limits_unreadable = true;
                        self.limits_owed = Some(NotAnswered::Unreadable);
                    }
                }
                self.next_limit = Some(now.later_by(TRIED_AGAIN));
                return;
            }
        };
        self.limits_owed = None;
        self.limits_unreadable = false;
        self.next_limit = limits.next;
        for kept in limits.passed {
            let run = (kept.space, kept.run);
            if self.aside.contains(&run) {
                continue;
            }
            let Some(made) = made(kept.first.limit) else {
                continue;
            };
            let settled = Settled::Made(made);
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
                    log::warn!(
                        "the store did not serve the record of a failure of an attempt of the run {} of the space {}: the limits are read again",
                        run.1.0,
                        run.0.as_str()
                    );
                    self.limits_owed = Some(NotAnswered::Unavailable);
                    let again = Some(now.later_by(TRIED_AGAIN));
                    self.next_limit = earliest(self.next_limit, again);
                }
                Err(NotSettled::Unreadable) => self.befall(&run, Befell::Aside(Case::Unreadable)),
            }
            yield_now().await;
        }
    }
}

/// Returns the failure that the engine makes of an attempt past `limit` (errors §3.1): its error type, a message with no value in it, no details, and another attempt allowed, as the type's row says; none where the row would refuse it, which none of the three does.
fn made(limit: Limit) -> Option<Made> {
    let message = match limit {
        Limit::Wait => "No worker was handed the attempt in its `timeout_seconds`.",
        Limit::Lost => "No beat came for 90 seconds.",
        Limit::Deadline => "The attempt had not ended by its deadline.",
    };
    Made::new(Failure {
        error: Error {
            error_type: limit.error_type().error_type(),
            message: message.to_owned(),
            details: None,
        },
        retryable: true,
        retry_after_seconds: None,
    })
    .ok()
}
