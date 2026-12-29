// SPDX-License-Identifier: Apache-2.0
//! What keeps the runs of each space: what runs asks of its store, to find the run that a start's key names, to keep a start, to write a run's record, and to answer `read` (starts §2, §3; record §1, §7; API §7.1).
//!
//! A start is kept all of it or none of it: its key where it has one, the `started` that it was judged to, the digest of the revision that the run runs, and the record's first write. A key names at most one run of its workflow in its space, for as long as the run's record is kept (starts §3): of starts kept at once with one key for one workflow in a space, one is kept, and each other is answered with the run that the key names, [`Keep::Named`], and nothing of it is kept. A key has no bound but the body's (starts §3), so an adapter keeps a key of any length.
//!
//! A run's record is kept as the texts of its parts, each a [`PartText`], and read back as those texts, byte for byte: what keeps them reads no member of a text, and knows no kind of part by its name, so a part of a kind that a later build writes is kept and given back as any other. A write is ordered (record §1, law R1): one whose number is not greater than the record's changes nothing and is answered as made, so a write that arrives late or twice changes nothing. One whose number is greater keeps each part that it carries where the part's `changed` is greater than the one held under its kind and its name, or where none is held, and its number becomes the record's. A runner's write carries each part that changed after the last write that it knows was made, so a write after one that was lost holds what the lost one changed. After the write that ends the run, a record changes in its labels alone (law R4), and no call of this port puts a label on a run: a write numbered past the one that ended the run is [`NotKept::Ended`]. The local runner makes each write of a live run's record from a [`NextWrite`] alone, the next after the record that it was made from and naming its run (record §1, §7), by the types of `KeptLiveRuns::step` and `KeptLiveRuns::hand_out`; [`KeptRuns::write`] takes any [`RecordWrite`], and that another caller hands it a `NextWrite`'s record is held by a reader. What makes a write the next is checked once, where a `NextWrite` is made: held by `a_write_that_is_not_the_next_after_its_record_is_refused`, in this port's tests.
//!
//! Beside the texts, an adapter keeps what a call of the port reads: the record's number, the key with the workflow that it names a run of, and that the run ended. It keeps also what the runner that goes on from the start reads, each runner through a port of its own, and no call of this port reads back: the revision's digest, for as long as the record is kept; and the start's `started` with the instant at which the start was taken, which together are the run's first occurrence. The write that ends the run takes the `started` and its instant away, which a run goes on from and nothing reads once it has ended (local §5, record §5); the revision's digest stays with the record, and the start's key stays. A run's workflow is kept for a key alone: every other reader has it in the run's own fields. [`suite`] holds none of the three: the suite of `kept-starts` holds what the Temporal runner reads of them (its clauses `Written` and `Ended`), and the suite of `kept-live-runs` what the local runner reads.
//!
//! What two adapters say alike of the port's types, this crate says once for both: a number of a record as a store keeps a whole number, [`whole`], and back, [`counted`]; and a [`NotKept`] made from the [`NotRead`] of what a start or a write reads.
//!
//! Each adapter passes [`suite`], which it is handed empty. Four things an adapter holds in its own tests, since [`suite`] cannot: its [`NotRead::Unavailable`] and [`NotKept::Unavailable`], since only it can make its store stop; its [`NotRead::Unreadable`] and [`NotKept::Unreadable`], since only it can plant in its store what it cannot read; that a start or a write that it answers [`NotKept::Unavailable`] is kept whole or not at all, since only it can make its store fail one part of the way through; and, against its store with two connections, that of two starts at once with one key, one is kept, since [`suite`] awaits each start before the next. `kinegraph-at-once` runs the suite, or a caller of the port, over an adapter that answers at once, with no runtime.

mod next;
mod suite;

use std::future::Future;
use std::num::NonZeroU64;

use access::Space;
use graphs::{Digest, WorkflowName};
use runs::record::{PartText, RecordWrite};
use runs::{Instant, RunId, StartKey, Started};

pub use next::NextWrite;
pub use suite::{Broken, Clause, numbered, suite, suite_start};

/// What keeps the runs of each space: each start with its key, and each run's record.
pub trait KeptRuns {
    /// Returns the run that `key` names among the starts of `workflow` kept in `space`, or none where no start of that workflow was kept there with that key (starts §2, §3). A run that ended is named still.
    fn named(
        &self,
        space: &Space,
        workflow: &WorkflowName,
        key: &StartKey,
    ) -> impl Future<Output = Result<Option<RunId>, NotRead>> + Send;

    /// Keeps `start` in `space`, all of it or none of it, where its key, if it has one, names no run of its workflow in the space, and answers [`Keep::Kept`]. Where the key names one, it keeps nothing of the start and answers that run, [`Keep::Named`].
    ///
    /// Finding the run that the key names and keeping are made in one transaction: of starts kept at once with one key, one is kept and each other is named. Each adapter holds this in its own tests, as the crate's head says, since [`suite`] cannot.
    ///
    /// # Errors
    ///
    /// [`NotKept::Unavailable`] where the store did not serve the call, and [`NotKept::Unreadable`] where what it holds, of what the start reads, cannot be read back as it was kept. Where it is [`NotKept::Unreadable`], nothing of the start is kept. Where it is [`NotKept::Unavailable`], it is kept whole or not at all, and this answer does not say which, as where the answer to the store's last step is lost: where it was kept, the same start again is [`Keep::Named`] with its run where it has a key, and [`NotKept::Unavailable`] where it has none. A start is never answered [`NotKept::NoRun`] or [`NotKept::Ended`].
    ///
    /// A start whose run is kept already in the space keeps nothing, its key neither, and is [`NotKept::Unavailable`]: the server makes each run's id, and none twice. A caller that is answered [`NotKept::Unavailable`] does not know whether the start was kept, so it asks no second time with the same run: the client that asks again with the start's key is answered with the run that the key names, if the first was kept, and one that asks again with no key starts another run (starts §3).
    fn start(
        &self,
        space: &Space,
        start: &KeptStart,
    ) -> impl Future<Output = Result<Keep, NotKept>> + Send;

    /// Returns the record of `run` in `space`, or none where no run of that id is kept in the space: its number, and each part whose `changed` is greater than `after`, or each part where `after` is none, in the order of [`PartText::order`]. Where `after` is not below the number, it holds no part.
    fn parts(
        &self,
        space: &Space,
        run: &RunId,
        after: Option<NonZeroU64>,
    ) -> impl Future<Output = Result<Option<KeptParts>, NotRead>> + Send;

    /// Writes `write` of the record of `run` in `space`, all of it or none of it. Where its number is not greater than the record's, it changes nothing and is answered as made. Where it is greater, each part is kept where its `changed` is greater than the one held under its kind and its name, or where none is held, with its place and its text, and the record's number becomes the write's. Where `write` ends the run, the run is ended, and the start's `started` is taken away with its instant.
    ///
    /// # Errors
    ///
    /// [`NotKept::NoRun`] where no run of that id is kept in the space; [`NotKept::Ended`] where a write that ended the run was made and `write` is numbered past it; [`NotKept::Unavailable`] and [`NotKept::Unreadable`] as for [`KeptRuns::start`]. Where it is [`NotKept::NoRun`], [`NotKept::Ended`] or [`NotKept::Unreadable`], nothing of the write is kept. Where it is [`NotKept::Unavailable`], it is kept whole or not at all, and this answer does not say which, as where the answer to the store's last step is lost: where it was kept, the same write again is answered as made.
    fn write(
        &self,
        space: &Space,
        run: &RunId,
        write: &RecordWrite,
    ) -> impl Future<Output = Result<(), NotKept>> + Send;
}

/// A start that was judged, as it is to be kept (starts §2).
#[derive(Clone, Debug, PartialEq)]
pub struct KeptStart {
    /// The workflow that the run is of.
    pub workflow: WorkflowName,
    /// The start's key, where it has one (starts §3).
    pub key: Option<StartKey>,
    /// The digest of the revision that the run runs: its workflow's live one, by which the start was judged (deployments §1).
    pub revision: Digest,
    /// The start that it was judged to, whole, which the run's first occurrence carries (starts §2, machine §2), with the run's id, which the server made for the start.
    pub started: Started,
    /// The instant at which the start was taken. It is kept with `started`, and taken away with it.
    pub at: Instant,
    /// The record's first write: numbered 1, of the run's own fields, `pending` (record §1).
    pub record: RecordWrite,
}

/// What a start's keeping answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Keep {
    /// The start is kept, all of it.
    Kept,
    /// The start's key names this run of its workflow in its space, and nothing of the start is kept (starts §3).
    Named(RunId),
}

/// A run's record as it is kept, or what changed in it after a number (record §7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptParts {
    /// The record's number.
    pub number: NonZeroU64,
    /// The parts, in the order of [`PartText::order`].
    pub parts: Vec<PartText>,
}

/// Why nothing is read of what is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotRead {
    /// What keeps the runs did not serve the call, for any cause but the one that [`NotRead::Unreadable`] names: it did not answer, it answered that it cannot for now, or it failed the call. Nothing is known of what it holds.
    Unavailable,
    /// What keeps the runs answered, and what it holds cannot be read back as it was kept: a value, a row, or the store's own structure, such as a table that is gone or a damaged page. Nothing that it gave is taken, and asking again is answered the same until what it holds is mended.
    Unreadable,
}

/// Why a start or a write is not answered as kept. Of [`NotKept::Unavailable`] alone, the start or the write may be kept all the same, as [`KeptRuns::start`] and [`KeptRuns::write`] say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotKept {
    /// No run of that id is kept in the space: a write's alone.
    NoRun,
    /// A write that ended the run was made, and this one is numbered past it: a write's alone (record law R4).
    Ended,
    /// What keeps the runs did not serve the call, as [`NotRead::Unavailable`] says of a read: the start or the write is kept whole or not at all, and this does not say which.
    Unavailable,
    /// What keeps the runs answered, and what it holds, of what the call reads, cannot be read back as it was kept, as [`NotRead::Unreadable`] says of a read.
    Unreadable,
}

/// Why a start or a write is not kept, where what the call reads was not read, as `not_read` says: [`NotRead::Unavailable`] is `Unavailable` and [`NotRead::Unreadable`] is `Unreadable`.
impl From<NotRead> for NotKept {
    fn from(not_read: NotRead) -> Self {
        match not_read {
            NotRead::Unavailable => Self::Unavailable,
            NotRead::Unreadable => Self::Unreadable,
        }
    }
}

/// Returns `number`, a record's, a part's `changed` or an occurrence's, as a store keeps a whole number: in 64 bits with a sign.
///
/// # Errors
///
/// [`NotRead::Unavailable`] where it is past 2⁶³ − 1, the last that such a number reaches.
pub fn whole(number: NonZeroU64) -> Result<i64, NotRead> {
    i64::try_from(number.get()).map_err(|_| NotRead::Unavailable)
}

/// Returns the number that `number`, a whole number that a store keeps, writes: a record's, a part's `changed`, an occurrence's or the last given. It is held to its range here, whatever the store's own check admits.
///
/// # Errors
///
/// [`NotRead::Unreadable`] where it is below 1, as none is written.
pub fn counted(number: i64) -> Result<NonZeroU64, NotRead> {
    (u64::try_from(number).ok())
        .and_then(NonZeroU64::new)
        .ok_or(NotRead::Unreadable)
}
