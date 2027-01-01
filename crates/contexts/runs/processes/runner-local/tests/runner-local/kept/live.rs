// SPDX-License-Identifier: Apache-2.0
//! The wrapper's calls of the port that keeps the live runs: each read and write of the tables, at the call that a test names its planted answer, and a run's occurrences given without its `started` where a test plants that.

use std::num::NonZeroU64;

use access::Space;
use graphs::KindAndVersion;
use kept_live_runs::{
    HandOut, KeptAttempt, KeptLiveRuns, Limits, LiveRun, NotBeaten, NotFired, NotHandedOut,
    NotRecorded, NotSettled, NotStepped, Occurrences, ReadyAttempts, StepWrite, Timers,
};
use kept_runs::NotRead;
use runs::{AttemptKey, Instant, MaxJobs, Message, RunId, Settled, TimerKey};

use super::{Store, answer_or_never};
use crate::plants::{Method, Plant, Written, misplanted};

impl KeptLiveRuns for Store {
    async fn live(&self) -> Result<Vec<LiveRun>, NotRead> {
        let answer = match self.planted(Method::Live) {
            Some(Plant::Unread(not_read)) => Some(Err(not_read)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::Messaged(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped
                | Plant::Beaten(_)
                | Plant::FiringsLeftOut
                | Plant::AnswerLost),
            ) => misplanted(Method::Live, &plant),
            None => self.read(self.tables.live()).await,
        };
        answer_or_never(answer).await
    }

    async fn occurrences(&self, space: &Space, run: &RunId) -> Result<Occurrences, NotRead> {
        let read = self.read(self.tables.occurrences(space, run)).await;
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
                | Plant::Messaged(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::Beaten(_)
                | Plant::FiringsLeftOut
                | Plant::AnswerLost),
            ) => misplanted(Method::Occurrences, &plant),
            None => read,
        };
        answer_or_never(answer).await
    }

    async fn step(&self, space: &Space, step: &StepWrite) -> Result<(), NotStepped> {
        let answer = match self.planted(Method::Step) {
            Some(Plant::Stepped(not_stepped)) => Some(Err(not_stepped)),
            Some(
                plant @ (Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::Unread(_)
                | Plant::Messaged(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped
                | Plant::Beaten(_)
                | Plant::FiringsLeftOut),
            ) => misplanted(Method::Step, &plant),
            planted @ (Some(Plant::AnswerLost) | None) => {
                let answer = self
                    .write(self.tables.step(space, step), |answer| {
                        answer.is_ok().then(|| Written {
                            method: Method::Step,
                            run: step.record().run().clone(),
                            taken: Some(step.taken()),
                            commands: Written::commands(step),
                            ends: step.record().record().ends,
                            polled: 0,
                        })
                    })
                    .await;
                told(planted.as_ref(), answer, NotStepped::Unavailable)
            }
        };
        answer_or_never(answer).await
    }

    async fn record_settled(
        &self,
        space: &Space,
        run: &RunId,
        key: &AttemptKey,
        settled: &Settled,
        now: Instant,
    ) -> Result<NonZeroU64, NotSettled> {
        let answer = match self.planted(Method::RecordSettled) {
            Some(Plant::Settled(not_settled)) => Some(Err(not_settled)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Unread(_)
                | Plant::Messaged(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped
                | Plant::Beaten(_)
                | Plant::FiringsLeftOut),
            ) => misplanted(Method::RecordSettled, &plant),
            planted @ (Some(Plant::AnswerLost) | None) => {
                let answer = self
                    .write(
                        self.tables.record_settled(space, run, key, settled, now),
                        |answer| {
                            answer
                                .is_ok()
                                .then(|| Written::not_a_step(Method::RecordSettled, run))
                        },
                    )
                    .await;
                told(planted.as_ref(), answer, NotSettled::Unavailable)
            }
        };
        answer_or_never(answer).await
    }

    async fn record_fired(
        &self,
        space: &Space,
        run: &RunId,
        key: &TimerKey,
        now: Instant,
    ) -> Result<NonZeroU64, NotFired> {
        let answer = match self.planted(Method::RecordFired) {
            Some(Plant::Fired(not_fired)) => Some(Err(not_fired)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Settled(_)
                | Plant::Unread(_)
                | Plant::Messaged(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped
                | Plant::Beaten(_)
                | Plant::FiringsLeftOut),
            ) => misplanted(Method::RecordFired, &plant),
            planted @ (Some(Plant::AnswerLost) | None) => {
                let answer = self
                    .write(self.tables.record_fired(space, run, key, now), |answer| {
                        answer
                            .is_ok()
                            .then(|| Written::not_a_step(Method::RecordFired, run))
                    })
                    .await;
                told(planted.as_ref(), answer, NotFired::Unavailable)
            }
        };
        answer_or_never(answer).await
    }

    async fn record_message(
        &self,
        space: &Space,
        run: &RunId,
        message: &Message,
        now: Instant,
    ) -> Result<NonZeroU64, NotRecorded> {
        let answer = match self.planted(Method::RecordMessage) {
            Some(Plant::Messaged(not_recorded)) => Some(Err(not_recorded)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::Unread(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped
                | Plant::Beaten(_)
                | Plant::FiringsLeftOut),
            ) => misplanted(Method::RecordMessage, &plant),
            planted @ (Some(Plant::AnswerLost) | None) => {
                let answer = self
                    .write(
                        self.tables.record_message(space, run, message, now),
                        |answer| {
                            answer
                                .is_ok()
                                .then(|| Written::not_a_step(Method::RecordMessage, run))
                        },
                    )
                    .await;
                told(planted.as_ref(), answer, NotRecorded::Unavailable)
            }
        };
        answer_or_never(answer).await
    }

    async fn timers(&self, until: Instant) -> Result<Timers, NotRead> {
        let answer = match self.planted(Method::Timers) {
            Some(Plant::Unread(not_read)) => Some(Err(not_read)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::Messaged(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped
                | Plant::Beaten(_)
                | Plant::FiringsLeftOut
                | Plant::AnswerLost),
            ) => misplanted(Method::Timers, &plant),
            None => self.read(self.tables.timers(until)).await,
        };
        answer_or_never(answer).await
    }

    async fn ready_attempts(
        &self,
        space: &Space,
        kinds: &[KindAndVersion],
        now: Instant,
        at_most: MaxJobs,
        leaving_out: &[RunId],
    ) -> Result<ReadyAttempts, NotRead> {
        let answer = match self.planted(Method::ReadyAttempts) {
            Some(Plant::Unread(not_read)) => Some(Err(not_read)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::Messaged(_)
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
                self.read(read).await
            }
        };
        answer_or_never(answer).await
    }

    async fn attempt(
        &self,
        space: &Space,
        key: &AttemptKey,
    ) -> Result<Option<KeptAttempt>, NotRead> {
        let answer = match self.planted(Method::Attempt) {
            Some(Plant::Unread(not_read)) => Some(Err(not_read)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::Messaged(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped
                | Plant::Beaten(_)
                | Plant::FiringsLeftOut
                | Plant::AnswerLost),
            ) => misplanted(Method::Attempt, &plant),
            None => self.read(self.tables.attempt(space, key)).await,
        };
        answer_or_never(answer).await
    }

    async fn hand_out(&self, space: &Space, hand_out: &HandOut) -> Result<(), NotHandedOut> {
        let answer = match self.planted(Method::HandOut) {
            Some(Plant::HandedOut(not_handed_out)) => Some(Err(not_handed_out)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::Unread(_)
                | Plant::Messaged(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped
                | Plant::Beaten(_)
                | Plant::FiringsLeftOut),
            ) => misplanted(Method::HandOut, &plant),
            planted @ (Some(Plant::AnswerLost) | None) => {
                let answer = self
                    .write(self.tables.hand_out(space, hand_out), |answer| {
                        answer
                            .is_ok()
                            .then(|| Written::not_a_step(Method::HandOut, hand_out.record().run()))
                    })
                    .await;
                told(planted.as_ref(), answer, NotHandedOut::Unavailable)
            }
        };
        answer_or_never(answer).await
    }

    async fn beat(&self, space: &Space, key: &AttemptKey, at: Instant) -> Result<(), NotBeaten> {
        let answer = match self.planted(Method::Beat) {
            Some(Plant::Beaten(not_beaten)) => Some(Err(not_beaten)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::Unread(_)
                | Plant::Messaged(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped
                | Plant::FiringsLeftOut
                | Plant::AnswerLost),
            ) => misplanted(Method::Beat, &plant),
            None => self.write(self.tables.beat(space, key, at), |_| None).await,
        };
        answer_or_never(answer).await
    }

    async fn limits(&self, until: Instant) -> Result<Limits, NotRead> {
        let answer = match self.planted(Method::Limits) {
            Some(Plant::Unread(not_read)) => Some(Err(not_read)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::Messaged(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped
                | Plant::Beaten(_)
                | Plant::FiringsLeftOut
                | Plant::AnswerLost),
            ) => misplanted(Method::Limits, &plant),
            None => self.read(self.tables.limits(until)).await,
        };
        answer_or_never(answer).await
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
