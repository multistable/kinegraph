// SPDX-License-Identifier: Apache-2.0
//! The module of the local runner's own port: [`KeptLiveRuns`] over the tables of what a live run goes on from, those of the occurrences, the progress, the attempts and the timers, beside what the store's module keeps of every run. Every statement of those four tables is this module's; what it asks of the store's tables is a statement that the store gives, sent in its own transaction, and the store sends [`cleared`] as a run ends.
//!
//! Each call is one transaction, a read in one round trip and a write in two (`crate::calls`), and each write is a live one, whose commit the gate minds (`crate::gate`). A write judges by what its first call read, in the port's order of refusals, and its second makes it, or it is rolled back.

mod reading;
mod writing;

use std::num::NonZeroU64;

use access::Space;
use graphs::KindAndVersion;
use kept_live_runs::{
    HandOut, KeptAttempt, KeptLiveRuns, Limits, LiveRun, NotBeaten, NotFired, NotHandedOut,
    NotRecorded, NotSettled, NotStepped, Occurrences, ReadyAttempts, StepWrite, Timers,
};
use kept_runs::NotRead;
use runs::{AttemptKey, Instant, MaxJobs, Message, RunId, Settled, TimerKey};

use crate::Tables;

pub(crate) use self::writing::cleared;

impl KeptLiveRuns for Tables {
    async fn live(&self) -> Result<Vec<LiveRun>, NotRead> {
        reading::live(&self.gate, &self.names).await
    }

    async fn occurrences(&self, space: &Space, run: &RunId) -> Result<Occurrences, NotRead> {
        reading::occurrences(&self.gate, &self.names, space, run).await
    }

    async fn step(&self, space: &Space, step: &StepWrite) -> Result<(), NotStepped> {
        writing::stepped(&self.gate, &self.names, space, step).await
    }

    async fn record_settled(
        &self,
        space: &Space,
        run: &RunId,
        key: &AttemptKey,
        settled: &Settled,
        now: Instant,
    ) -> Result<NonZeroU64, NotSettled> {
        writing::settled(&self.gate, &self.names, space, run, (key, settled), now).await
    }

    async fn record_fired(
        &self,
        space: &Space,
        run: &RunId,
        key: &TimerKey,
        now: Instant,
    ) -> Result<NonZeroU64, NotFired> {
        writing::fired(&self.gate, &self.names, space, run, key, now).await
    }

    async fn record_message(
        &self,
        space: &Space,
        run: &RunId,
        message: &Message,
        now: Instant,
    ) -> Result<NonZeroU64, NotRecorded> {
        writing::messaged(&self.gate, &self.names, space, run, message, now).await
    }

    async fn timers(&self, until: Instant) -> Result<Timers, NotRead> {
        reading::timers(&self.gate, &self.names, until).await
    }

    async fn ready_attempts(
        &self,
        space: &Space,
        kinds: &[KindAndVersion],
        now: Instant,
        at_most: MaxJobs,
        leaving_out: &[RunId],
    ) -> Result<ReadyAttempts, NotRead> {
        let when = (now, at_most);
        reading::ready(&self.gate, &self.names, space, kinds, when, leaving_out).await
    }

    async fn attempt(
        &self,
        space: &Space,
        key: &AttemptKey,
    ) -> Result<Option<KeptAttempt>, NotRead> {
        reading::attempt(&self.gate, &self.names, space, key).await
    }

    async fn hand_out(&self, space: &Space, hand_out: &HandOut) -> Result<(), NotHandedOut> {
        writing::handed(&self.gate, &self.names, space, hand_out).await
    }

    async fn beat(&self, space: &Space, key: &AttemptKey, at: Instant) -> Result<(), NotBeaten> {
        writing::beaten(&self.gate, &self.names, space, key, at).await
    }

    async fn limits(&self, until: Instant) -> Result<Limits, NotRead> {
        reading::limits(&self.gate, &self.names, until).await
    }
}
