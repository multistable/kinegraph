// SPDX-License-Identifier: Apache-2.0
//! The adapter's keeping of what a runner goes on from, by this port: each call served where the fault lets it be, under the one lock.

use std::future::{Future, ready};
use std::num::NonZeroU64;

use access::Space;
use graphs::KindAndVersion;
use kinegraph_kept_live_runs::{
    HandOut, KeptAttempt, KeptLimit, KeptLiveRuns, KeptTimer, Limit, Limits, LiveRun, NotBeaten,
    NotFired, NotHandedOut, NotRead, NotRecorded, NotSettled, NotStepped, Occurrences,
    ReadyAttempt, ReadyAttempts, Recorded, StepWrite, Timers,
};
use runs::{AttemptKey, Instant, MaxJobs, Message, Occurrence, RunId, Settled, TimerKey};

use super::{Call, Fault, Keeping, Kept, Occurred, Place, Run};

impl KeptLiveRuns for Keeping {
    fn live(&self) -> impl Future<Output = Result<Vec<LiveRun>, NotRead>> + Send {
        if let Some(not) = self.unserved(Call::Reads) {
            return ready(Err(not));
        }
        let kept = self.kept.lock().unwrap();
        let taken = |id: &RunId, run: &Run| {
            let first = (kept.runs.iter()).find(|((_, of), _)| of == id);
            first
                .filter(|_| self.has(Fault::TakenAnySpace))
                .map_or(run.taken, |(_, first)| first.taken)
        };
        let mut live: Vec<LiveRun> = (kept.runs.iter())
            .filter(|(_, run)| !run.ended)
            .map(|((space, id), run)| LiveRun {
                space: space.clone(),
                run: id.clone(),
                revision: run.revision.clone(),
                taken: NonZeroU64::new(taken(id, run)),
            })
            .collect();
        if self.has(Fault::LiveIdsDown) {
            live.sort_by(|one, other| (&one.space, &other.run).cmp(&(&other.space, &one.run)));
        }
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
        step: &StepWrite,
    ) -> impl Future<Output = Result<(), NotStepped>> + Send {
        if let Some(not) = self.unserved(Call::Writes) {
            return ready(Err(not.into()));
        }
        let mut kept = self.kept.lock().unwrap();
        let Kept { records, runs, .. } = &mut *kept;
        let run = step.record().run();
        let place = Place {
            records,
            space,
            run,
        };
        let answer = match runs.get_mut(&(space.clone(), run.clone())) {
            None => Err(NotStepped::NotNext),
            Some(row) => self.stepped(place, row, step),
        };
        if answer.is_ok() && step.record().record().ends {
            self.end_the_rest(Fault::StepEndsItsSpace, runs, |of, id| {
                of == space && id != run
            });
        }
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
            return ready(Err(not.into()));
        }
        let mut kept = self.kept.lock().unwrap();
        let Kept { runs, counters, .. } = &mut *kept;
        let another_s = (runs.iter())
            .filter(|((of, _), _)| of == space && self.has(Fault::SettledOfAnyRun))
            .find_map(|(_, run)| run.attempts.get(key).cloned());
        let found = if self.has(Fault::SettledAnySpace) {
            (runs.iter_mut())
                .find(|((_, id), _)| id == run)
                .map(|(_, kept)| kept)
        } else {
            runs.get_mut(&(space.clone(), run.clone()))
        };
        let answer = match found {
            None => Err(NotSettled::Unknown),
            Some(run) => {
                if let Some(row) = another_s {
                    run.attempts.entry(key.clone()).or_insert(row);
                }
                self.settled(counters, (space, run), (key, settled), now)
            }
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
            return ready(Err(not.into()));
        }
        let mut kept = self.kept.lock().unwrap();
        let Kept { runs, counters, .. } = &mut *kept;
        let another_s = (runs.iter())
            .filter(|((of, id), _)| {
                of == space && self.has(Fault::FiredOfAnyRun)
                    || id == run && self.has(Fault::FiredAnySpace)
            })
            .find_map(|(_, run)| run.timers.get(key).copied());
        let Some(kept_run) = runs.get_mut(&(space.clone(), run.clone())) else {
            return ready(Err(NotFired::NotSet));
        };
        if kept_run.ended {
            return ready(Err(NotFired::Ended));
        }
        let set = if self.has(Fault::TimerKept) {
            kept_run.timers.get(key).copied()
        } else {
            kept_run.timers.remove(key).or(another_s)
        };
        if set.is_none() {
            return ready(Err(NotFired::NotSet));
        }
        let number = self.give(counters, space, kept_run, Occurred::Fired);
        let occurrence = Occurrence::TimerFired { key: key.clone() };
        kept_run.occurrences.insert(number.get(), (now, occurrence));
        ready(Ok(number))
    }

    fn record_message(
        &self,
        space: &Space,
        run: &RunId,
        message: &Message,
        now: Instant,
    ) -> impl Future<Output = Result<NonZeroU64, NotRecorded>> + Send {
        if let Some(not) = self.unserved(Call::Writes) {
            return ready(Err(not.into()));
        }
        let mut kept = self.kept.lock().unwrap();
        let Kept { runs, counters, .. } = &mut *kept;
        let any_space = self.has(Fault::MessageAnySpace);
        let Some((_, kept_run)) =
            (runs.iter_mut()).find(|((of, id), _)| id == run && (of == space || any_space))
        else {
            return ready(Err(if self.has(Fault::MessageEndedOfNone) {
                NotRecorded::Ended
            } else {
                NotRecorded::NotKept
            }));
        };
        if kept_run.ended && !self.has(Fault::MessageAfterTheEnd) {
            return ready(Err(NotRecorded::Ended));
        }
        let occurrence = Occurrence::Message(message.clone());
        let before = (kept_run.occurrences.iter())
            .find(|(_, (_, kept))| *kept == occurrence && self.has(Fault::MessageOnce))
            .map(|(number, _)| *number);
        let over = (self.has(Fault::MessageOverLast)).then_some(kept_run.given.0);
        let number = before
            .or(over)
            .and_then(NonZeroU64::new)
            .unwrap_or_else(|| self.give(counters, space, kept_run, Occurred::Message));
        if self.has(Fault::MessageTakesTheStart) {
            kept_run.taken = kept_run.taken.max(1);
        }
        if !self.has(Fault::MessageDropped) {
            kept_run.occurrences.insert(number.get(), (now, occurrence));
        }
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
        if self.has(Fault::TimersKeysDown) {
            set.sort_by(|one, other| (one.at, &other.key.0).cmp(&(other.at, &one.key.0)));
        } else {
            set.sort_by(|one, other| (one.at, &one.key.0).cmp(&(other.at, &other.key.0)));
        }
        let next = (set.iter()).map(|timer| timer.at).find(|at| *at > until);
        let came = (set.into_iter())
            .filter(|timer| {
                if self.has(Fault::TimersBeforeOnly) {
                    timer.at < until
                } else {
                    timer.at <= until
                }
            })
            .collect();
        ready(Ok(Timers { came, next }))
    }

    fn ready_attempts(
        &self,
        space: &Space,
        kinds: &[KindAndVersion],
        now: Instant,
        at_most: MaxJobs,
        leaving_out: &[RunId],
    ) -> impl Future<Output = Result<ReadyAttempts, NotRead>> + Send {
        if let Some(not) = self.unserved(Call::Reads) {
            return ready(Err(not));
        }
        let kept = self.kept.lock().unwrap();
        let open: Vec<(&Space, bool, ReadyAttempt)> = (kept.runs.iter())
            .filter(|(_, run)| !run.ended || self.has(Fault::NextOfEnded))
            .flat_map(|((held, id), run)| {
                (run.attempts.values()).filter_map(move |row| {
                    let past_the_end = run.ended && self.has(Fault::NextOfEnded);
                    let attempt = if past_the_end {
                        &row.opened
                    } else {
                        row.attempt.as_ref()?
                    };
                    let waits = row.handed_out_at.is_none() || self.has(Fault::HandedOutReady);
                    let open = !row.ended || self.has(Fault::ReadyEnded);
                    let kind = KindAndVersion::of(&attempt.kind, &attempt.version);
                    let asked = self.has(Fault::AnyKind) || kinds.contains(&kind);
                    (waits && open && asked).then(|| {
                        let ready = ReadyAttempt {
                            run: id.clone(),
                            attempt: attempt.clone(),
                        };
                        (held, run.ended, ready)
                    })
                })
            })
            .collect();
        let left_out = |ready: &ReadyAttempt| leaving_out.contains(&ready.run);
        let every_space = self.has(Fault::AnySpace) || self.has(Fault::NextAnySpace);
        let next = (open.iter())
            .filter(|(held, _, _)| *held == space || every_space)
            .filter(|(_, _, ready)| !left_out(ready) || self.has(Fault::NextOfLeftOut))
            .map(|(_, _, ready)| ready.attempt.not_before)
            .filter(|at| *at > now && !self.has(Fault::NoNext))
            .min();
        let mut attempts: Vec<ReadyAttempt> = (open.into_iter())
            .filter(|(held, ended, _)| !ended && (*held == space || self.has(Fault::AnySpace)))
            .map(|(_, _, ready)| ready)
            .filter(|ready| !left_out(ready) || self.has(Fault::LeftOutGiven))
            .filter(|ready| ready.attempt.not_before <= now || self.has(Fault::Early))
            .collect();
        if self.has(Fault::ByKey) {
            attempts.sort_by(|one, other| one.attempt.key.cmp(&other.attempt.key));
        } else {
            attempts.sort_by(|one, other| {
                (one.attempt.not_before, &one.attempt.key)
                    .cmp(&(other.attempt.not_before, &other.attempt.key))
            });
        }
        if !self.has(Fault::AnyCount) {
            attempts.truncate(usize::from(at_most.jobs()));
        }
        ready(Ok(ReadyAttempts { attempts, next }))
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
            .filter(|((held, _), _)| held == space || self.has(Fault::AttemptAnySpace))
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
        hand_out: &HandOut,
    ) -> impl Future<Output = Result<(), NotHandedOut>> + Send {
        if let Some(not) = self.unserved(Call::Writes) {
            return ready(Err(not.into()));
        }
        let mut kept = self.kept.lock().unwrap();
        let Kept { records, runs, .. } = &mut *kept;
        let run = hand_out.record().run();
        let place = Place {
            records,
            space,
            run,
        };
        let answer = match runs.get_mut(&(space.clone(), run.clone())) {
            None => Err(NotHandedOut::NotWaiting),
            Some(row) => self.handed(place, row, hand_out),
        };
        ready(answer)
    }

    fn beat(
        &self,
        space: &Space,
        key: &AttemptKey,
        at: Instant,
    ) -> impl Future<Output = Result<(), NotBeaten>> + Send {
        if let Some(not) = self.unserved(Call::Writes) {
            return ready(Err(not.into()));
        }
        let mut kept = self.kept.lock().unwrap();
        let any_space = self.has(Fault::BeatAnySpace);
        if self.has(Fault::BeatInEverySpace) {
            for (_, run) in (kept.runs.iter_mut()).filter(|((of, _), _)| of != space) {
                let _moved = self.beaten(Some(run), key, at);
            }
        }
        let run = (kept.runs.iter_mut())
            .find(|((of, _), run)| (of == space || any_space) && run.attempts.contains_key(key))
            .map(|(_, run)| run);
        ready(self.beaten(run, key, at))
    }

    fn limits(&self, until: Instant) -> impl Future<Output = Result<Limits, NotRead>> + Send {
        if let Some(not) = self.unserved(Call::Reads) {
            return ready(Err(not));
        }
        let kept = self.kept.lock().unwrap();
        let first_space = kept.runs.keys().next().map(|(space, _)| space.clone());
        let mut kept_limits: Vec<KeptLimit> = (kept.runs.iter())
            .filter(|((space, _), run)| {
                (!run.ended || self.has(Fault::LimitOfEndedRun))
                    && (!self.has(Fault::LimitsOneSpace) || Some(space) == first_space.as_ref())
            })
            .flat_map(|((space, id), run)| {
                (run.attempts.iter())
                    .filter(|(_, row)| !row.ended || self.has(Fault::LimitOfSettled))
                    .filter(|(_, row)| !(self.has(Fault::NoWait) && row.first.limit == Limit::Wait))
                    .map(|(key, row)| KeptLimit {
                        space: space.clone(),
                        run: id.clone(),
                        key: key.clone(),
                        first: self.as_given(row.first),
                    })
            })
            .collect();
        kept_limits.sort_by(|one, other| {
            let at = one.first.at.cmp(&other.first.at);
            let key = one.key.0.cmp(&other.key.0);
            let space = one.space.cmp(&other.space);
            if self.has(Fault::LimitsByKey) {
                key.then(at).then(space)
            } else if self.has(Fault::LimitsBySpace) {
                at.then(space).then(key)
            } else if self.has(Fault::LimitsKeysDown) {
                at.then(key.reverse()).then(space)
            } else {
                at.then(key).then(space)
            }
        });
        let next = (kept_limits.iter())
            .map(|limit| limit.first.at)
            .filter(|at| *at > until)
            .min()
            .filter(|_| !self.has(Fault::LimitsNoNext));
        let passed = (kept_limits.into_iter())
            .filter(|limit| {
                if self.has(Fault::BeforeOnly) {
                    limit.first.at < until
                } else {
                    limit.first.at <= until
                }
            })
            .collect();
        ready(Ok(Limits { passed, next }))
    }
}
