// SPDX-License-Identifier: Apache-2.0
//! The adapter's keeping of a beat and of the limits as the read gives them, as the fault has each.

use kinegraph_kept_live_runs::{FirstLimit, Limit, NotBeaten};
use runs::record::Worker;
use runs::{AttemptKey, Instant};

use super::{Fault, Keeping, Run};

impl Keeping {
    /// Returns `first` as the limits' read gives it, as the fault has it.
    pub(super) fn as_given(&self, first: FirstLimit) -> FirstLimit {
        let limit = match first.limit {
            Limit::Deadline if self.has(Fault::LostOnly) => Limit::Lost,
            Limit::Lost if self.has(Fault::DeadlineOnly) => Limit::Deadline,
            Limit::Wait | Limit::Lost | Limit::Deadline => first.limit,
        };
        FirstLimit { limit, ..first }
    }

    /// Keeps a beat at `at` of the attempt `key` of `run`, where `run` holds it.
    pub(super) fn beaten(
        &self,
        run: Option<&mut Run>,
        key: &AttemptKey,
        at: Instant,
    ) -> Result<(), NotBeaten> {
        let Some(run) = run else {
            return Err(NotBeaten::Unknown);
        };
        let ended_run = run.ended;
        let Some(row) = run.attempts.get_mut(key) else {
            return Err(NotBeaten::Unknown);
        };
        if self.has(Fault::BeatEndedBeforeHandOut) && row.ended {
            return Err(NotBeaten::Ended);
        }
        let Some(handed_out_at) = row.handed_out_at else {
            if self.has(Fault::BeatEndedFirst) && ended_run {
                return Err(NotBeaten::Ended);
            }
            return if self.has(Fault::BeatOfAnyAttempt) {
                Ok(())
            } else {
                Err(NotBeaten::Unknown)
            };
        };
        let ended = (row.ended && !self.has(Fault::BeatAfterTheEnd)) || ended_run;
        let passed = row.first.at <= at && !self.has(Fault::BeatPastItsLimit);
        if ended || passed {
            return Err(NotBeaten::Ended);
        }
        let timeout = row.opened.timeout_seconds;
        if self.has(Fault::BeatMovesEveryLimit) {
            row.first = FirstLimit::handed_out(Some(&any_worker()), handed_out_at, timeout).beaten(
                handed_out_at,
                at,
                timeout,
            );
        } else if !self.has(Fault::BeatIgnored) {
            row.first = row.first.beaten(handed_out_at, at, timeout);
        }
        Ok(())
    }
}

/// Returns a worker that a fault hands an attempt out to, whoever it was handed out to.
pub(super) fn any_worker() -> Worker {
    Worker {
        name: "any".to_owned(),
        build: "any".to_owned(),
    }
}
