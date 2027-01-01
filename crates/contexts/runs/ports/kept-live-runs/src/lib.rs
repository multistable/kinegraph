// SPDX-License-Identifier: Apache-2.0
//! What the local runner keeps of each live run in its store, beside what [`KeptRuns`](kept_runs::KeptRuns) keeps of every run (local §1): the run's occurrences, each with its instant, and each attempt and each timer that is open; and the two writes of the run's record that this runner alone makes, a step's and a hand-out's (local §3, §4; record §1).
//!
//! Every write of a live run's record that the local runner makes is a [`NextWrite`](kept_runs::NextWrite), made from two records of one run, the one before and the one after, and naming that run: its number is the first's, `from`, and it holds no part, or its number is `from + 1` and it holds a part, and every part that it holds was changed at that number. [`NextWrite::after`](kept_runs::NextWrite::after) makes one; a step's write, [`StepWrite::new`], makes one from the records before and after the step, with a write for each `run` and `set_timer` that the step asks, each of that run and open in the record after it, and one for each attempt and each timer that the record after it opens, and with `finish` and no other write where the record's write ends the run, as the record ends it; of an attempt at the work of a mounted process, which nothing under the local runner runs, a step writes the settlement in place of the attempt, as failed with `attempt.no_runner`, and that is an occurrence that the step records ([`StepWrite::with_no_runner`], [`NoRunner`]); and [`HandOut::new`] makes a hand-out's from the record before it, by the machine's own function, so that its attempt, its instant, its write and the attempt's first limit are one; of an attempt handed to no worker, the server's own work, that limit is its deadline, since no beat is asked of it. An adapter reads what it is handed, takes the run from the write, and never holds whether the write is the next or of that run. The store keeps a call that carries one whole only where it still holds the record numbered `from`, and otherwise keeps nothing of it: not the record, not the taking of an occurrence, not a command's write and not a mark ([`NotStepped::OtherRecord`], [`NotHandedOut::OtherRecord`]). So a write that arrives late is refused here, where [`KeptRuns::write`](kept_runs::KeptRuns::write) answers it as made; on every write that the law lets through the two agree, since each part that it carries was changed after every part that the store holds.
//!
//! The store reads no clock: every instant is its caller's, read as the run's order reaches the call. It numbers a run's occurrences in the order in which it records them, never by their instants, with no gap and no repeat, also where two recordings of one run meet; the start's `started` is occurrence 1, at the instant at which the start was taken, which `KeptRuns` keeps. A runner starts from the record that the start wrote ([`record_at_start`](machine::record_at_start)), never from none: the run's first step is a write after record 1. The local runner makes no [`KeptRuns::write`](kept_runs::KeptRuns::write) of a live run: its writes are [`KeptLiveRuns::step`] and [`KeptLiveRuns::hand_out`]. [`KeptLiveRuns::live`], [`KeptLiveRuns::timers`] and [`KeptLiveRuns::limits`] have no bound in this build, since no page gives one; [`KeptLiveRuns::ready_attempts`] gives at most a take's [`MaxJobs`]. Which limit of an attempt comes first, and its instant, is [`FirstLimit`]'s alone, as a step opens the attempt, as it is handed out and at each beat (worker §4); an adapter keeps what it gives, and writes the limit by [`Limit::word`]. An instant that a statement of an adapter compares is written and read back by [`instants`]. A call that names a run that the space does not keep answers by its own refusal: a step [`NotStepped::NotNext`], a settlement [`NotSettled::Unknown`], a timer's firing [`NotFired::NotSet`], a message [`NotRecorded::NotKept`], and a hand-out [`NotHandedOut::NotWaiting`]. A call judges first whether the space keeps the run and then whether a write ended it: a run that ended answers the call's `Ended`, whatever else the call would be refused for, but for a worker's settlement of an attempt that was never handed out, which answers [`NotSettled::Unknown`] whether the run is live or has ended, and also where the run never had the attempt (worker §3); the suite's clauses `Empty`, `NeverHandedOut` and `Ended` hold this. Where this port's rows and the record's number both refuse a call, an adapter may answer either refusal: the suite arranges no such call.
//!
//! A write of this port that is answered `Unavailable` was kept whole or not at all, and the answer does not say which. By the time that it is so answered, which of the two is settled, or no later call is served until it is: every later call that is served, of this port or of [`KeptRuns`](kept_runs::KeptRuns) over the same store, sees the write, or none ever does. So an adapter whose commit may be in flight waits for its outcome, or ends it, before it answers, or serves no later call of either port until it is known; and a caller that reads after that answer reads what was kept.
//!
//! One adapter crate gives this port and [`KeptRuns`](kept_runs::KeptRuns) over one store, each in a module of its own, and the module of this port writes no table of the other's. The write of a record has its one home in the other's module, which gives it over an open transaction, as a function that makes it or as the statements that do; and that module judges the number: where the store holds another than the one that the write was made from, it neither makes the write nor gives it, and says so. That module also reads whether the run had ended, and of a run that had, nothing is written. Each adapter passes [`suite`], which it is handed empty and as an adapter of both ports. Beside it, [`walking`] gives the runs that the suite walks and each write as the suite makes it, so that an adapter's own tests make theirs so too. An adapter holds in its own tests what [`suite`] cannot: its `Unavailable` and its `Unreadable`, since only it can make its store stop or plant in it what it cannot read; against its store with two connections, two hand-outs of one attempt, two recordings of one run, two messages and a message and a settlement among them, two steps of one run over one occurrence, a step and a hand-out of one run made from one record, a settlement and a hand-out of one attempt, a beat and a settlement or a hand-out of one attempt, and a read during a step that writes what it reads; a step, a hand-out, a recording and a beat each stopped at each of its statements before its commit, which leaves nothing (local J1), where a lost answer to the commit itself may leave the whole; that no later call of either port is served before it is settled whether a write of this port that was answered `Unavailable` was kept; and that a run that ended keeps no occurrence, no timer and no attempt's text. The port's own tests keep in memory with an adapter that holds the one that `KeptRuns`' tests give its callers under one lock with what a runner goes on from, and checks a write's number under that lock.

pub mod instants;
mod limits;
mod next;
mod standing;
mod suite;
pub mod walking;

use std::future::Future;
use std::num::NonZeroU64;

use access::Space;
use graphs::{Digest, KindAndVersion};
use runs::{Attempt, AttemptKey, Instant, MaxJobs, Message, Occurrence, RunId, Settled, TimerKey};

/// Why nothing is read of what is kept: the one refusal of a read of both ports, since one store keeps what each keeps.
pub use kept_runs::NotRead;
pub use limits::{FirstLimit, Limit, deadline, limit_of};
pub use next::{HandOut, NoRunner, StepWrite, Write};
pub use standing::{Marks, Progress};
pub use suite::{Broken, Clause, suite};

/// What the local runner keeps of each live run in its store, beside what `KeptRuns` keeps of every run (local §1).
pub trait KeptLiveRuns {
    /// Returns each live run of the store, in every space, in the order of their spaces and then of their ids, each compared byte by byte: its space, its id, the digest of its revision, and the number of the last occurrence that was taken, none where none was (local §6). A run whose record is `pending` is live.
    fn live(&self) -> impl Future<Output = Result<Vec<LiveRun>, NotRead>> + Send;

    /// Returns the occurrences that the store holds for the live run `run` of `space`, in the order of their numbers, each with its instant, and the number of the last that was taken (local §2). Occurrence 1 is the start's `started`, at the instant at which the start was taken. In this build, which writes no snapshot, they are every occurrence from 1. None where no live run of that id is kept in `space`.
    fn occurrences(
        &self,
        space: &Space,
        run: &RunId,
    ) -> impl Future<Output = Result<Occurrences, NotRead>> + Send;

    /// Makes one step of the run of `space` that `step.record()` names whole, or nothing of it (local §3, J1): takes the occurrence `step.taken()`, carries out each write of `step.writes()` in their order, each attempt kept with its wait as its first limit ([`FirstLimit::waiting`]), and, in place of one at the work of a mounted process, the occurrence that [`NoRunner::occurrence`] gives recorded as the run's next, at [`NoRunner::at`], with nothing kept of the attempt; and writes the run's record by `step.record()`. Where the record's write ends the run, the run is ended, the start's `started` and its instant are removed, and its occurrences, its timers and the text of each of its attempts are removed; each attempt's key and its marks stay while the record is kept (local §5).
    ///
    /// # Errors
    ///
    /// In this order, but that where the store's rows refuse the step as [`NotStepped::NotNext`] and the record's number refuses it as [`NotStepped::OtherRecord`], an adapter may answer either: [`NotStepped::Ended`] where the run has ended; [`NotStepped::NotNext`] where `step.taken()` is not the number after the last that was taken, or no occurrence of it is recorded, a run that the space does not keep among them; [`NotStepped::OtherRecord`] where the store does not hold the record that `step.record()` was made from; and [`NotStepped::Unavailable`] and [`NotStepped::Unreadable`]. In each but [`NotStepped::Unavailable`], nothing of the step is kept. At [`NotStepped::Unavailable`], the step is kept whole or not at all, and the answer does not say which, as where the answer to the store's commit is lost.
    fn step(
        &self,
        space: &Space,
        step: &StepWrite,
    ) -> impl Future<Output = Result<(), NotStepped>> + Send;

    /// Records the settlement `settled` of the attempt `key` of the run `run` of `space` as the run's next occurrence, at `now`, and ends the attempt, in one transaction (local §4; worker §4: an attempt ends once). A worker's settlement, [`Settled::Given`], is recorded only for an attempt that was handed out; the engine's, [`Settled::Made`], needs no hand-out. Returns the occurrence's number: the last that the run was given, plus one.
    ///
    /// # Errors
    ///
    /// In this order: [`NotSettled::Unknown`] where `settled` is a worker's and the run holds no attempt `key` or the attempt was never handed out, whether the run is live or has ended (worker §3); [`NotSettled::Ended`] where the run has ended; [`NotSettled::Unknown`] where the run holds no attempt `key`, a run that the space does not keep among them; [`NotSettled::Ended`] where the attempt has ended (worker §4); and [`NotSettled::Unavailable`] and [`NotSettled::Unreadable`]. In each but [`NotSettled::Unavailable`], nothing is recorded. At [`NotSettled::Unavailable`], the settlement is recorded and the attempt ended, whole or not at all, and the answer does not say which, as where the answer to the store's commit is lost.
    fn record_settled(
        &self,
        space: &Space,
        run: &RunId,
        key: &AttemptKey,
        settled: &Settled,
        now: Instant,
    ) -> impl Future<Output = Result<NonZeroU64, NotSettled>> + Send;

    /// Records that the timer `key` of the run `run` of `space` fired, as the run's next occurrence, at `now`, and removes the timer, in one transaction: a timer fires once. Returns the occurrence's number: the last that the run was given, plus one.
    ///
    /// # Errors
    ///
    /// In this order: [`NotFired::Ended`] where the run has ended; [`NotFired::NotSet`] where no timer `key` of the run is set, since it fired already or was never set, a run that the space does not keep among them; and [`NotFired::Unavailable`] and [`NotFired::Unreadable`]. In each but [`NotFired::Unavailable`], nothing is recorded. At [`NotFired::Unavailable`], the firing is recorded and the timer removed, whole or not at all, and the answer does not say which, as where the answer to the store's commit is lost.
    fn record_fired(
        &self,
        space: &Space,
        run: &RunId,
        key: &TimerKey,
        now: Instant,
    ) -> impl Future<Output = Result<NonZeroU64, NotFired>> + Send;

    /// Records `message`, sent to the run `run` of `space`, as the run's next occurrence, at `now`, in one transaction (local §2). Returns the occurrence's number: the last that the run was given, plus one. It judges nothing of the message, so a second of one id is recorded under a number of its own: what a message comes to is the machine's, as the step that takes it is made (foundations §2.5).
    ///
    /// # Errors
    ///
    /// In this order: [`NotRecorded::NotKept`] where the space does not keep the run; [`NotRecorded::Ended`] where the run has ended; and [`NotRecorded::Unavailable`] and [`NotRecorded::Unreadable`]. In each but [`NotRecorded::Unavailable`], nothing is recorded. At [`NotRecorded::Unavailable`], the message is recorded whole or not at all, and the answer does not say which, as where the answer to the store's commit is lost.
    fn record_message(
        &self,
        space: &Space,
        run: &RunId,
        message: &Message,
        now: Instant,
    ) -> impl Future<Output = Result<NonZeroU64, NotRecorded>> + Send;

    /// Returns each timer of the store, in every space, whose instant came at or before `until`, in the order of their instants and then of their keys, compared byte by byte; and the instant of the first timer after `until`, none where none is set (local §6: each timer whose instant came fires).
    fn timers(&self, until: Instant) -> impl Future<Output = Result<Timers, NotRead>> + Send;

    /// Returns at most `at_most` attempts of `space` that a worker carrying `kinds` may be handed at `now` (local §4, worker §4): those of a live run that is not among `leaving_out`, that are neither handed out nor ended, of a kind and version among `kinds`, whose ready instant, the attempt's `not_before`, which its record writes as `ready_at` (record §2.3), is at or before `now`. They come in the order of their ready instants, and within one instant of their keys, compared byte by byte. `next` is the earliest ready instant after `now` among the attempts of such a run, of those kinds, that are neither handed out nor ended, none where there is none: an attempt of a run left out wakes nobody. `leaving_out` names the runs of `space` of which the caller hands out no attempt (local §7), and may be empty.
    fn ready_attempts(
        &self,
        space: &Space,
        kinds: &[KindAndVersion],
        now: Instant,
        at_most: MaxJobs,
        leaving_out: &[RunId],
    ) -> impl Future<Output = Result<ReadyAttempts, NotRead>> + Send;

    /// Returns the attempt `key` of `space` as the store holds it: its run, when it was handed out, whether it has ended, and its text while its run is live. None where the store holds no attempt of that key.
    fn attempt(
        &self,
        space: &Space,
        key: &AttemptKey,
    ) -> impl Future<Output = Result<Option<KeptAttempt>, NotRead>> + Send;

    /// Hands out the attempt `hand_out.attempt()` of the run of `space` that `hand_out.record()` names, at `hand_out.at()`, and writes the run's record by `hand_out.record()`, in one transaction, before the reply leaves (local §4, worker §4). The worker that it was handed out to, where it was handed out to one, is in the record's write alone, in the part of the attempt's firing (record §2.2, §2.3): no call of this port reads it back. The store keeps `hand_out.first_limit()` as the attempt's first limit from then on. One call hands out one attempt.
    ///
    /// # Errors
    ///
    /// In this order, but that where the store's rows refuse the hand-out as [`NotHandedOut::NotWaiting`] and the record's number refuses it as [`NotHandedOut::OtherRecord`], an adapter may answer either: [`NotHandedOut::Ended`] where the run has ended; [`NotHandedOut::NotWaiting`] where the attempt was handed out already or has ended, or the run holds no such attempt, a run that the space does not keep among them (worker §4: an attempt is handed out at most once); [`NotHandedOut::OtherRecord`] where the store does not hold the record that `hand_out.record()` was made from; and [`NotHandedOut::Unavailable`] and [`NotHandedOut::Unreadable`]. In each but [`NotHandedOut::Unavailable`], nothing of the hand-out is kept. At [`NotHandedOut::Unavailable`], the hand-out is kept whole or not at all, and the answer does not say which, as where the answer to the store's commit is lost.
    fn hand_out(
        &self,
        space: &Space,
        hand_out: &HandOut,
    ) -> impl Future<Output = Result<(), NotHandedOut>> + Send;

    /// Keeps a beat at `at` of the attempt `key` of `space` (local §4, worker §4): where the first limit that the store keeps for it is [`Limit::Lost`], it becomes what [`FirstLimit::beaten`] gives, the 90 seconds counted from the later of its hand-out's instant and its latest beat's, so that beats kept in either order keep one limit, and a beat at an instant before the latest's is kept and leaves it as it is; where it is the wait or the deadline, a beat leaves it as it is. So the latest beat's instant is written only where its 90 seconds come before the deadline.
    ///
    /// # Errors
    ///
    /// In this order: [`NotBeaten::Unknown`] where `space` keeps no attempt `key`, or keeps one that was never handed out, whether it or its run has ended or not; [`NotBeaten::Ended`] where the attempt has ended at `at`; and [`NotBeaten::Unavailable`] and [`NotBeaten::Unreadable`]. In each but [`NotBeaten::Unavailable`], nothing is written. At [`NotBeaten::Unavailable`], the beat is written whole or not at all, and the answer does not say which, as where the answer to the store's commit is lost.
    fn beat(
        &self,
        space: &Space,
        key: &AttemptKey,
        at: Instant,
    ) -> impl Future<Output = Result<(), NotBeaten>> + Send;

    /// Returns each attempt of the store, in every space, that has not ended and whose run has not ended, whose first limit is at or before `until`, each with that limit and its instant (worker §4), in the order of those instants, then of their keys, then of their spaces, each compared byte by byte; and the instant of the first limit after `until` of such an attempt, none where there is none.
    fn limits(&self, until: Instant) -> impl Future<Output = Result<Limits, NotRead>> + Send;
}

/// A live run of the store (local §6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveRun {
    /// The run's space.
    pub space: Space,
    /// The run's id.
    pub run: RunId,
    /// The digest of the revision that the run runs.
    pub revision: Digest,
    /// The number of the last occurrence that was taken, none where none was.
    pub taken: Option<NonZeroU64>,
}

/// The occurrences that the store holds for a live run (local §2).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Occurrences {
    /// The number of the last that was taken, none where none was.
    pub taken: Option<NonZeroU64>,
    /// Each, in the order of their numbers.
    pub recorded: Vec<Recorded>,
}

/// An occurrence as the store recorded it.
#[derive(Clone, Debug, PartialEq)]
pub struct Recorded {
    /// Its number among the run's occurrences.
    pub number: NonZeroU64,
    /// The instant at which it was recorded, which its caller gave.
    pub at: Instant,
    /// The occurrence.
    pub occurrence: Occurrence,
}

/// The timers whose instant came, and the instant of the next.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Timers {
    /// Each timer whose instant came, in the order of their instants and then of their keys.
    pub came: Vec<KeptTimer>,
    /// The instant of the first timer after the one asked for, none where none is set.
    pub next: Option<Instant>,
}

/// The attempts that a worker may be handed, and the instant at which the next is ready.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReadyAttempts {
    /// Each attempt that is ready, in the order of their ready instants and then of their keys.
    pub attempts: Vec<ReadyAttempt>,
    /// The earliest ready instant after the one asked for, none where no attempt of the kinds asked for, of a run that is not left out, is ready later.
    pub next: Option<Instant>,
}

/// An attempt that a worker may be handed, with its run.
#[derive(Clone, Debug, PartialEq)]
pub struct ReadyAttempt {
    /// The attempt's run.
    pub run: RunId,
    /// The attempt, as the step that asked for it wrote it.
    pub attempt: Attempt,
}

/// A timer of a live run, as the store keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptTimer {
    /// The run's space.
    pub space: Space,
    /// The run's id.
    pub run: RunId,
    /// The timer's key.
    pub key: TimerKey,
    /// The instant at which it fires.
    pub at: Instant,
}

/// The attempts whose first limit has passed, and the instant of the next.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Limits {
    /// Each attempt whose first limit is at or before the instant asked for, in the order of those instants, then of their keys, then of their spaces.
    pub passed: Vec<KeptLimit>,
    /// The first limit after the instant asked for, none where none is kept.
    pub next: Option<Instant>,
}

/// An attempt whose first limit has passed, as the store keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptLimit {
    /// The run's space.
    pub space: Space,
    /// The run's id.
    pub run: RunId,
    /// The attempt's key.
    pub key: AttemptKey,
    /// The limit that it passed first, and its instant.
    pub first: FirstLimit,
}

/// An attempt as the store keeps it.
#[derive(Clone, Debug, PartialEq)]
pub struct KeptAttempt {
    /// The attempt's run.
    pub run: RunId,
    /// The instant at which it was handed out, none where it was not.
    pub handed_out_at: Option<Instant>,
    /// Whether it has ended.
    pub ended: bool,
    /// Its text, as the step that asked for it wrote it; none once its run has ended.
    pub attempt: Option<Attempt>,
}

/// Why a step is not kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotStepped {
    /// The run has ended (local §5).
    Ended,
    /// The occurrence that the step takes is not the next to take, or is not recorded (local §2: occurrences are taken one at a time, in the order of their numbers).
    NotNext,
    /// The step's write was made from a record other than the one that the store holds, below it or above it.
    OtherRecord,
    /// The store did not serve the call, as [`NotRead::Unavailable`] says of a read: nothing is known of what was kept.
    Unavailable,
    /// What the store holds, of what the call reads, cannot be read back, as [`NotRead::Unreadable`] says of a read.
    Unreadable,
}

/// Why a settlement is not recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotSettled {
    /// The run holds no such attempt, or a worker settled an attempt that was never handed out (worker §3: `unknown`).
    Unknown,
    /// The run has ended, or the attempt has (worker §4: `ended`).
    Ended,
    /// The store did not serve the call, as [`NotRead::Unavailable`] says of a read: nothing is known of what was kept.
    Unavailable,
    /// What the store holds, of what the call reads, cannot be read back, as [`NotRead::Unreadable`] says of a read.
    Unreadable,
}

/// Why a timer's firing is not recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotFired {
    /// The run has ended.
    Ended,
    /// No such timer of the run is set: it fired already, or was never set.
    NotSet,
    /// The store did not serve the call, as [`NotRead::Unavailable`] says of a read: nothing is known of what was kept.
    Unavailable,
    /// What the store holds, of what the call reads, cannot be read back, as [`NotRead::Unreadable`] says of a read.
    Unreadable,
}

/// Why a message is not recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotRecorded {
    /// The space keeps no run of that id.
    NotKept,
    /// The run has ended (foundations §2.5: `run_ended`, of which nothing is kept).
    Ended,
    /// The store did not serve the call, as [`NotRead::Unavailable`] says of a read: nothing is known of what was kept.
    Unavailable,
    /// What the store holds, of what the call reads, cannot be read back, as [`NotRead::Unreadable`] says of a read.
    Unreadable,
}

/// Why an attempt is not handed out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotHandedOut {
    /// The run has ended.
    Ended,
    /// The attempt does not wait to be handed out (worker §4): it was handed out already, or has ended, or the run holds no such attempt. Since [`HandOut::new`] makes no hand-out of an attempt that its record says was handed out, "handed out already" is reached alone only from a store whose rows and record disagree.
    NotWaiting,
    /// The hand-out's write was made from a record other than the one that the store holds, below it or above it.
    OtherRecord,
    /// The store did not serve the call, as [`NotRead::Unavailable`] says of a read: nothing is known of what was kept.
    Unavailable,
    /// What the store holds, of what the call reads, cannot be read back, as [`NotRead::Unreadable`] says of a read.
    Unreadable,
}

/// Why a beat is not kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotBeaten {
    /// The space keeps no such attempt, or keeps one that was never handed out (worker §3: `unknown`).
    Unknown,
    /// The attempt has ended at the beat's instant (worker §4: a `beat` for one is answered `stop`): it is marked ended, its run has ended, or its first limit is at or before that instant, which the worker page counts as ended whether or not a settlement is recorded (local §6).
    Ended,
    /// The store did not serve the call, as [`NotRead::Unavailable`] says of a read: nothing is known of what was kept.
    Unavailable,
    /// What the store holds, of what the call reads, cannot be read back, as [`NotRead::Unreadable`] says of a read.
    Unreadable,
}

/// Why a step is not kept, where what the call reads was not read, as `not_read` says: [`NotRead::Unavailable`] is `Unavailable` and [`NotRead::Unreadable`] is `Unreadable`.
impl From<NotRead> for NotStepped {
    fn from(not_read: NotRead) -> Self {
        match not_read {
            NotRead::Unavailable => Self::Unavailable,
            NotRead::Unreadable => Self::Unreadable,
        }
    }
}

/// Why a settlement is not recorded, where what the call reads was not read, as `not_read` says: [`NotRead::Unavailable`] is `Unavailable` and [`NotRead::Unreadable`] is `Unreadable`.
impl From<NotRead> for NotSettled {
    fn from(not_read: NotRead) -> Self {
        match not_read {
            NotRead::Unavailable => Self::Unavailable,
            NotRead::Unreadable => Self::Unreadable,
        }
    }
}

/// Why a timer's firing is not recorded, where what the call reads was not read, as `not_read` says: [`NotRead::Unavailable`] is `Unavailable` and [`NotRead::Unreadable`] is `Unreadable`.
impl From<NotRead> for NotFired {
    fn from(not_read: NotRead) -> Self {
        match not_read {
            NotRead::Unavailable => Self::Unavailable,
            NotRead::Unreadable => Self::Unreadable,
        }
    }
}

/// Why a message is not recorded, where what the call reads was not read, as `not_read` says: [`NotRead::Unavailable`] is `Unavailable` and [`NotRead::Unreadable`] is `Unreadable`.
impl From<NotRead> for NotRecorded {
    fn from(not_read: NotRead) -> Self {
        match not_read {
            NotRead::Unavailable => Self::Unavailable,
            NotRead::Unreadable => Self::Unreadable,
        }
    }
}

/// Why an attempt is not handed out, where what the call reads was not read, as `not_read` says: [`NotRead::Unavailable`] is `Unavailable` and [`NotRead::Unreadable`] is `Unreadable`.
impl From<NotRead> for NotHandedOut {
    fn from(not_read: NotRead) -> Self {
        match not_read {
            NotRead::Unavailable => Self::Unavailable,
            NotRead::Unreadable => Self::Unreadable,
        }
    }
}

/// Why a beat is not kept, where what the call reads was not read, as `not_read` says: [`NotRead::Unavailable`] is `Unavailable` and [`NotRead::Unreadable`] is `Unreadable`.
impl From<NotRead> for NotBeaten {
    fn from(not_read: NotRead) -> Self {
        match not_read {
            NotRead::Unavailable => Self::Unavailable,
            NotRead::Unreadable => Self::Unreadable,
        }
    }
}
