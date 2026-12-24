// SPDX-License-Identifier: Apache-2.0
//! The adapter's keeping of what a runner goes on from, by this port: each call served where the fault lets it be, under the one lock.

use std::future::{Future, ready};
use std::num::NonZeroU64;

use access::Space;
use kinegraph_kept_live_runs::{
    HandOut, KeptAttempt, KeptLiveRuns, KeptTimer, LiveRun, NotFired, NotHandedOut, NotRead,
    NotSettled, NotStepped, Occurrences, Recorded, StepWrite, Timers,
};
use runs::{AttemptKey, Instant, Occurrence, RunId, Settled, TimerKey};

use super::{Call, Fault, Keeping, Kept, Occurred};

impl KeptLiveRuns for Keeping {
    fn live(&self) -> impl Future<Output = Result<Vec<LiveRun>, NotRead>> + Send {
        if let Some(not) = self.unserved(Call::Reads) {
            return ready(Err(not));
        }
        let kept = self.kept.lock().unwrap();
        let mut live: Vec<LiveRun> = (kept.runs.iter())
            .filter(|(_, run)| !run.ended)
            .map(|((space, id), run)| LiveRun {
                space: space.clone(),
                run: id.clone(),
                revision: run.revision.clone(),
                taken: NonZeroU64::new(run.taken),
            })
            .collect();
        if self.has(Fault::MadeUp) {
            live.push(LiveRun {
                space: "made-up".parse().unwrap(),
                run: RunId("made-up".to_owned()),
                revision: format!("sha256:{}", "a".repeat(64)).parse().unwrap(),
                taken: None,
            });
        }
        ready(Ok(live))
    }

    fn occurrences(
        &self,
        space: &Space,
        run: &RunId,
    ) -> impl Future<Output = Result<Occurrences, NotRead>> + Send {
        if let Some(not) = self.unserved(Call::Reads) {
            return ready(Err(not));
        }
        let kept = self.kept.lock().unwrap();
        let Some(run) = kept.run(space, run, self.fault).filter(|run| !run.ended) else {
            return ready(Ok(Occurrences::default()));
        };
        let start = (run.start.iter())
            .filter(|_| !self.has(Fault::NoStart))
            .map(|(started, at)| (1, *at, Occurrence::Started(started.clone())));
        let later = (run.occurrences.iter())
            .map(|(number, (at, occurrence))| (*number, *at, occurrence.clone()));
        let recorded = start
            .chain(later)
            .map(|(number, at, occurrence)| Recorded {
                number: NonZeroU64::new(number).unwrap(),
                at,
                occurrence,
            })
            .collect();
        ready(Ok(Occurrences {
            taken: NonZeroU64::new(run.taken),
            recorded,
        }))
    }

    fn step(
        &self,
        space: &Space,
        run: &RunId,
        step: &StepWrite,
    ) -> impl Future<Output = Result<(), NotStepped>> + Send {
        if let Some(not) = self.unserved(Call::Writes) {
            return ready(Err(match not {
                NotRead::Unavailable => NotStepped::Unavailable,
                NotRead::Unreadable => NotStepped::Unreadable,
            }));
        }
        let mut kept = self.kept.lock().unwrap();
        let answer = match kept.runs.get_mut(&(space.clone(), run.clone())) {
            None => Err(NotStepped::NotNext),
            Some(run) => self.stepped(run, step),
        };
        ready(answer)
    }

    fn record_settled(
        &self,
        space: &Space,
        run: &RunId,
        key: &AttemptKey,
        settled: &Settled,
        now: Instant,
    ) -> impl Future<Output = Result<NonZeroU64, NotSettled>> + Send {
        if let Some(not) = self.unserved(Call::Writes) {
            return ready(Err(match not {
                NotRead::Unavailable => NotSettled::Unavailable,
                NotRead::Unreadable => NotSettled::Unreadable,
            }));
        }
        let mut kept = self.kept.lock().unwrap();
        let Kept { runs, counters, .. } = &mut *kept;
        let answer = match runs.get_mut(&(space.clone(), run.clone())) {
            None => Err(NotSettled::Unknown),
            Some(run) => self.settled(counters, (space, run), (key, settled), now),
        };
        ready(answer)
    }

    fn record_fired(
        &self,
        space: &Space,
        run: &RunId,
        key: &TimerKey,
        now: Instant,
    ) -> impl Future<Output = Result<NonZeroU64, NotFired>> + Send {
        if let Some(not) = self.unserved(Call::Writes) {
            return ready(Err(match not {
                NotRead::Unavailable => NotFired::Unavailable,
                NotRead::Unreadable => NotFired::Unreadable,
            }));
        }
        let mut kept = self.kept.lock().unwrap();
        let Kept { runs, counters, .. } = &mut *kept;
        let Some(kept_run) = runs.get_mut(&(space.clone(), run.clone())) else {
            return ready(Err(NotFired::NotSet));
        };
        if kept_run.ended {
            return ready(Err(NotFired::Ended));
        }
        let set = if self.has(Fault::TimerKept) {
            kept_run.timers.get(key).copied()
        } else {
            kept_run.timers.remove(key)
        };
        if set.is_none() {
            return ready(Err(NotFired::NotSet));
        }
        let number = self.give(counters, space, kept_run, Occurred::Fired);
        let occurrence = Occurrence::TimerFired { key: key.clone() };
        kept_run.occurrences.insert(number.get(), (now, occurrence));
        ready(Ok(number))
    }

    fn timers(&self, until: Instant) -> impl Future<Output = Result<Timers, NotRead>> + Send {
        if let Some(not) = self.unserved(Call::Reads) {
            return ready(Err(not));
        }
        let kept = self.kept.lock().unwrap();
        let mut set: Vec<KeptTimer> = (kept.runs.iter())
            .filter(|(_, run)| !run.ended)
            .flat_map(|((space, id), run)| {
                (run.timers.iter()).map(|(key, at)| KeptTimer {
                    space: space.clone(),
                    run: id.clone(),
                    key: key.clone(),
                    at: *at,
                })
            })
            .collect();
        set.sort_by(|one, other| (one.at, &one.key.0).cmp(&(other.at, &other.key.0)));
        let next = (set.iter()).map(|timer| timer.at).find(|at| *at > until);
        let came = set.into_iter().filter(|timer| timer.at <= until).collect();
        ready(Ok(Timers { came, next }))
    }

    fn attempt(
        &self,
        space: &Space,
        key: &AttemptKey,
    ) -> impl Future<Output = Result<Option<KeptAttempt>, NotRead>> + Send {
        if let Some(not) = self.unserved(Call::Reads) {
            return ready(Err(not));
        }
        let kept = self.kept.lock().unwrap();
        let found = (kept.runs.iter())
            .filter(|((held, _), _)| held == space)
            .find_map(|((_, id), run)| {
                run.attempts.get(key).map(|row| KeptAttempt {
                    run: id.clone(),
                    handed_out_at: row.handed_out_at,
                    ended: row.ended,
                    attempt: row.attempt.clone(),
                })
            });
        ready(Ok(found))
    }

    fn hand_out(
        &self,
        space: &Space,
        run: &RunId,
        hand_out: &HandOut,
    ) -> impl Future<Output = Result<(), NotHandedOut>> + Send {
        if let Some(not) = self.unserved(Call::Writes) {
            return ready(Err(match not {
                NotRead::Unavailable => NotHandedOut::Unavailable,
                NotRead::Unreadable => NotHandedOut::Unreadable,
            }));
        }
        let mut kept = self.kept.lock().unwrap();
        let answer = match kept.runs.get_mut(&(space.clone(), run.clone())) {
            None => Err(NotHandedOut::NotReady),
            Some(run) => self.handed(run, hand_out),
        };
        ready(answer)
    }
}
