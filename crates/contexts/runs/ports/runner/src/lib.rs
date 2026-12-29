// SPDX-License-Identifier: Apache-2.0
//! What runs asks of a runner (foundations §5): to carry out a run whose start was written, and the suite that each runner's tests run, by which two runners give the same run (foundations §3, L13); and [`Clock`], through which runs reads the server's clock and waits on it, with its suite and a clock that the test moves.
//!
//! A start is written before it is carried out: with its `started`, in one transaction of the server's store, under either runner (local §2, Temporal runner §2). [`Runner::carry_out`] is what follows the write. The local runner and the Temporal runner each implement it, from `processes`, and the host hands runs' application the local runner.
//!
//! A start that is written and not carried out at once is carried out with no call asking again. Under the local runner, a start that the runner was never handed, or did not take, is carried out once its task next reads the list of its store's live runs, with each of which it goes on: as the next server starts (local §6), or, where this server's list was not answered as it started and its task goes on, as it is read again, at most the runner's `TRIED_AGAIN` later each time; under the Temporal runner, the runner's look at its runs carries it out (Temporal runner §2, §8). So the start's caller is answered `started` once the start is written, whatever [`Runner::carry_out`] returns.
//!
//! [`suite`] is what each runner's tests run, the rehearsal's among them, which implements no [`Runner`]: the cases of the thin workflow and of two waits, run whole through the runner by a [`Driver`] of the runner's own tests, which give the observations of foundations §3 and the commands in their order. This crate's own tests run it over the machine's steps with no runner around them, the rehearsal's tests over the rehearsal, and the local runner's over the local runner, and the Temporal runner's over the Temporal runner. The local runner holds in its own tests what [`suite`] cannot: of its laws (local §8), J1 and J2. The suite holds no clause of R2 with a write lost at each step (record §8) for the runners that the tree holds: the local runner writes a run's record in its step's transaction (local §3), the rehearsal writes none through a store, and the Temporal runner's writes are activities, which can be lost and made again, so its own tests hold R2 for it, in `processes/runner-temporal`, by `each_write_whose_first_try_is_lost_is_made_again`.

pub mod clock;
mod suite;

use std::future::Future;

use access::Space;
use runs::RunId;

pub use clock::Clock;
pub use suite::{
    Broken, Case, Clause, CommandSeen, Driver, FiringSeen, Observed, PhaseSeen, Ran, RunSeen,
    TokenSeen, Unfinished, case, cases, graph_of, observed, suite,
};

/// A runner: what carries out the machine's commands and keeps its occurrences (foundations §5), here the local runner or the Temporal runner.
pub trait Runner {
    /// Carries out the run `run` of `space`, whose start was written whole, with its `started`: under the local runner, its `started` is taken; under the Temporal runner, the run's program is started, and Temporal refuses a second with its id (Temporal runner §2). A run that is carried out twice counts once.
    ///
    /// # Errors
    ///
    /// [`Unavailable`]. The start stays written, and it is carried out with no call asking again: under the local runner, by the server that starts next, and by nothing sooner (local §6); under the Temporal runner, by the runner's look at its runs (Temporal runner §8).
    fn carry_out(
        &self,
        space: &Space,
        run: &RunId,
    ) -> impl Future<Output = Result<(), Unavailable>> + Send;
}

/// The runner did not serve what was asked of it, whatever the cause: what it carries runs on, such as its store or Temporal, did not serve it, or the runner has ended. Nothing is lost by it, and what follows is said where it is answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unavailable;
