// SPDX-License-Identifier: Apache-2.0
//! What the Temporal runner reads back of the starts that were written, beside what [`KeptRuns`](kept_runs::KeptRuns) keeps (Temporal runner §2, §8): a start's `started`, the instant at which it was taken and its revision's digest, which the run's program goes on from; and the starts of pending runs, which the runner's look at its runs starts.
//!
//! It reads what `KeptRuns` keeps of a start and no call of that port reads back, and keeps nothing of its own. A start's run is pending from the write that keeps it, which numbers the run's record 1, until a write numbered past it: the write after the run's first step. The write that ends the run takes the start's `started` and its instant away, so a run that ended is read as none, and is pending no longer.
//!
//! An adapter of this port is an adapter of `KeptRuns` too, over the same store. Each adapter passes [`suite`], which it is handed empty and as an adapter of both ports. What [`suite`] cannot hold, an adapter's [`NotRead::Unavailable`] and its [`NotRead::Unreadable`], is held by the tests of each adapter of a store, which alone can make its store stop or plant in it what it cannot read: for runs' tables in SQLite, those of `crates/contexts/runs/infrastructure/runs-sqlite/tests/runs-sqlite/unreadable.rs` and `crates/contexts/runs/infrastructure/runs-sqlite/tests/runs-sqlite/unavailable.rs`.

mod suite;

use std::future::Future;

use access::Space;
use graphs::Digest;
use runs::{Instant, RunId, Started};

pub use kept_runs::NotRead;
pub use suite::{Broken, Clause, suite};

/// What the Temporal runner reads back of the starts that were written (Temporal runner §2, §8).
pub trait KeptStarts {
    /// Returns what the start of `run` in `space` was kept with: its `started`, the instant at which it was taken, and the digest of the revision that the run runs; none where the space keeps no run of that id, or where the write that ended the run took the `started` away.
    ///
    /// # Errors
    ///
    /// [`NotRead::Unavailable`] where the store did not serve the call, and [`NotRead::Unreadable`] where what it holds cannot be read back as it was kept.
    fn written(
        &self,
        space: &Space,
        run: &RunId,
    ) -> impl Future<Output = Result<Option<Written>, NotRead>> + Send;

    /// Returns each start, of every space, whose run is pending: whose run's record is numbered 1, which no write has passed; in the order of [`Pending::order`].
    ///
    /// # Errors
    ///
    /// [`NotRead::Unavailable`] and [`NotRead::Unreadable`] as for [`KeptStarts::written`].
    fn pending(&self) -> impl Future<Output = Result<Vec<Pending>, NotRead>> + Send;
}

/// What a start was kept with, as the run's program goes on from it (Temporal runner §2).
#[derive(Clone, Debug, PartialEq)]
pub struct Written {
    /// The start that it was judged to, whole, which the run's first occurrence carries (starts §2, machine §2).
    pub started: Started,
    /// The instant at which the start was taken.
    pub at: Instant,
    /// The digest of the revision that the run runs (deployments §1).
    pub revision: Digest,
}

/// A start whose run is `pending` (Temporal runner §8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    /// The run's space.
    pub space: Space,
    /// The run's id.
    pub run: RunId,
    /// The instant at which the start was taken.
    pub at: Instant,
}

impl Pending {
    /// Returns the start's place in the order of the port's list: the instant at which it was taken, compared as an instant, then its space, then its run's id, the two compared byte by byte.
    #[must_use]
    pub fn order(&self) -> (Instant, &Space, &str) {
        (self.at, &self.space, &self.run.0)
    }
}
