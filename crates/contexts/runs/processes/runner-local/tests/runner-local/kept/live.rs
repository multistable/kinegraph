// SPDX-License-Identifier: Apache-2.0
//! The wrapper's calls of the port that keeps the live runs: each read and write of the tables, at the call that a test names its planted answer, and a run's occurrences given without its `started` where a test plants that.

use std::future::Future;
use std::num::NonZeroU64;

use access::Space;
use at_once::at_once;
use graphs::KindAndVersion;
use kept_live_runs::{
    HandOut, KeptAttempt, KeptLiveRuns, Limits, LiveRun, NotBeaten, NotFired, NotHandedOut,
    NotSettled, NotStepped, Occurrences, ReadyAttempts, StepWrite, Timers,
};
use kept_runs::NotRead;
use runs::{AttemptKey, Instant, MaxJobs, RunId, Settled, TimerKey};

use super::{Store, answer_or_never};
use crate::plants::{Method, Plant, Written, misplanted};

impl KeptLiveRuns for Store {
    fn live(&self) -> impl Future<Output = Result<Vec<LiveRun>, NotRead>> + Send {
        let answer = match self.planted(Method::Live) {
            Some(Plant::Unread(not_read)) => Some(Err(not_read)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped
                | Plant::Beaten(_)
                | Plant::FiringsLeftOut
                | Plant::AnswerLost),
            ) => misplanted(Method::Live, &plant),
            None => self.read(self.tables.live()),
        };
        answer_or_never(answer)
    }

    fn occurrences(
        &self,
        space: &Space,
        run: &RunId,
    ) -> impl Future<Output = Result<Occurrences, NotRead>> + Send {
        let read = self.read(self.tables.occurrences(space, run));
        let answer = match self.planted(Method::Occurrences) {
            Some(Plant::Unread(not_read)) => Some(Err(not_read)),
            Some(Plant::StartedDropped) => read.map(|read| {
                read.map(|mut occurrences| {
                    (occurrences.recorded).retain(|recorded| recorded.number != NonZeroU64::MIN);
                    occurrences
                })
            }),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::Beaten(_)
                | Plant::FiringsLeftOut
                | Plant::AnswerLost),
            ) => misplanted(Method::Occurrences, &plant),
            None => read,
        };
        answer_or_never(answer)
    }

    fn step(
        &self,
        space: &Space,
        step: &StepWrite,
    ) -> impl Future<Output = Result<(), NotStepped>> + Send {
        let answer = match self.planted(Method::Step) {
            Some(Plant::Stepped(not_stepped)) => Some(Err(not_stepped)),
            Some(
                plant @ (Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::Unread(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped
                | Plant::Beaten(_)
                | Plant::FiringsLeftOut),
            ) => misplanted(Method::Step, &plant),
            planted @ (Some(Plant::AnswerLost) | None) => {
                let answer = self.write(
                    || at_once(self.tables.step(space, step)).unwrap(),
                    |answer| {
                        answer.is_ok().then(|| Written {
                            method: Method::Step,
                            run: step.record().run().clone(),
                            taken: Some(step.taken()),
                            commands: Written::commands(step),
                            ends: step.record().record().ends,
                            polled: 0,
                        })
                    },
                );
                told(planted.as_ref(), answer, NotStepped::Unavailable)
            }
        };
        answer_or_never(answer)
    }

    fn record_settled(
        &self,
        space: &Space,
        run: &RunId,
        key: &AttemptKey,
        settled: &Settled,
        now: Instant,
    ) -> impl Future<Output = Result<NonZeroU64, NotSettled>> + Send {
        let answer = match self.planted(Method::RecordSettled) {
            Some(Plant::Settled(not_settled)) => Some(Err(not_settled)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Unread(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped
                | Plant::Beaten(_)
                | Plant::FiringsLeftOut),
            ) => misplanted(Method::RecordSettled, &plant),
            planted @ (Some(Plant::AnswerLost) | None) => {
                let answer = self.write(
                    || at_once(self.tables.record_settled(space, run, key, settled, now)).unwrap(),
                    |answer| {
                        answer
                            .is_ok()
                            .then(|| Written::not_a_step(Method::RecordSettled, run))
                    },
                );
                told(planted.as_ref(), answer, NotSettled::Unavailable)
            }
        };
        answer_or_never(answer)
    }

    fn record_fired(
        &self,
        space: &Space,
        run: &RunId,
        key: &TimerKey,
        now: Instant,
    ) -> impl Future<Output = Result<NonZeroU64, NotFired>> + Send {
        let answer = match self.planted(Method::RecordFired) {
            Some(Plant::Fired(not_fired)) => Some(Err(not_fired)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Settled(_)
                | Plant::Unread(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped
                | Plant::Beaten(_)
                | Plant::FiringsLeftOut),
            ) => misplanted(Method::RecordFired, &plant),
            planted @ (Some(Plant::AnswerLost) | None) => {
                let answer = self.write(
                    || at_once(self.tables.record_fired(space, run, key, now)).unwrap(),
                    |answer| {
                        answer
                            .is_ok()
                            .then(|| Written::not_a_step(Method::RecordFired, run))
                    },
                );
                told(planted.as_ref(), answer, NotFired::Unavailable)
            }
        };
        answer_or_never(answer)
    }

    fn timers(&self, until: Instant) -> impl Future<Output = Result<Timers, NotRead>> + Send {
        let answer = match self.planted(Method::Timers) {
            Some(Plant::Unread(not_read)) => Some(Err(not_read)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped
                | Plant::Beaten(_)
                | Plant::FiringsLeftOut
                | Plant::AnswerLost),
            ) => misplanted(Method::Timers, &plant),
            None => self.read(self.tables.timers(until)),
        };
        answer_or_never(answer)
    }

    fn ready_attempts(
        &self,
        space: &Space,
        kinds: &[KindAndVersion],
        now: Instant,
        at_most: MaxJobs,
        leaving_out: &[RunId],
    ) -> impl Future<Output = Result<ReadyAttempts, NotRead>> + Send {
        let answer = match self.planted(Method::ReadyAttempts) {
            Some(Plant::Unread(not_read)) => Some(Err(not_read)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped
                | Plant::Beaten(_)
                | Plant::FiringsLeftOut
                | Plant::AnswerLost),
            ) => misplanted(Method::ReadyAttempts, &plant),
            None => {
                let read = self
                    .tables
                    .ready_attempts(space, kinds, now, at_most, leaving_out);
                self.read(read)
            }
        };
        answer_or_never(answer)
    }

    fn attempt(
        &self,
        space: &Space,
        key: &AttemptKey,
    ) -> impl Future<Output = Result<Option<KeptAttempt>, NotRead>> + Send {
        let answer = match self.planted(Method::Attempt) {
            Some(Plant::Unread(not_read)) => Some(Err(not_read)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped
                | Plant::Beaten(_)
                | Plant::FiringsLeftOut
                | Plant::AnswerLost),
            ) => misplanted(Method::Attempt, &plant),
            None => self.read(self.tables.attempt(space, key)),
        };
        answer_or_never(answer)
    }

    fn hand_out(
        &self,
        space: &Space,
        hand_out: &HandOut,
    ) -> impl Future<Output = Result<(), NotHandedOut>> + Send {
        let answer = match self.planted(Method::HandOut) {
            Some(Plant::HandedOut(not_handed_out)) => Some(Err(not_handed_out)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::Unread(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped
                | Plant::Beaten(_)
                | Plant::FiringsLeftOut),
            ) => misplanted(Method::HandOut, &plant),
            planted @ (Some(Plant::AnswerLost) | None) => {
                let answer = self.write(
                    || at_once(self.tables.hand_out(space, hand_out)).unwrap(),
                    |answer| {
                        answer
                            .is_ok()
                            .then(|| Written::not_a_step(Method::HandOut, hand_out.record().run()))
                    },
                );
                told(planted.as_ref(), answer, NotHandedOut::Unavailable)
            }
        };
        answer_or_never(answer)
    }

    fn beat(
        &self,
        space: &Space,
        key: &AttemptKey,
        at: Instant,
    ) -> impl Future<Output = Result<(), NotBeaten>> + Send {
        let answer = match self.planted(Method::Beat) {
            Some(Plant::Beaten(not_beaten)) => Some(Err(not_beaten)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::Unread(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped
                | Plant::FiringsLeftOut
                | Plant::AnswerLost),
            ) => misplanted(Method::Beat, &plant),
            None => self.write(
                || at_once(self.tables.beat(space, key, at)).unwrap(),
                |_| None,
            ),
        };
        answer_or_never(answer)
    }

    fn limits(&self, until: Instant) -> impl Future<Output = Result<Limits, NotRead>> + Send {
        let answer = match self.planted(Method::Limits) {
            Some(Plant::Unread(not_read)) => Some(Err(not_read)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped
                | Plant::Beaten(_)
                | Plant::FiringsLeftOut
                | Plant::AnswerLost),
            ) => misplanted(Method::Limits, &plant),
            None => self.read(self.tables.limits(until)),
        };
        answer_or_never(answer)
    }
}

/// Returns what a write that the tables answered with `answer` is answered: that, where nothing is planted at its call, and `unavailable` where `planted` is, the tables having kept the write; none where the server was ended. Panics where the tables refused a write whose answer is to be lost, since nothing of it is kept.
fn told<T, E>(
    planted: Option<&Plant>,
    answer: Option<Result<T, E>>,
    unavailable: E,
) -> Option<Result<T, E>> {
    if planted.is_none() {
        return answer;
    }
    answer.map(|answer| {
        assert!(
            answer.is_ok(),
            "the tables refused a write whose answer is lost"
        );
        Err(unavailable)
    })
}
