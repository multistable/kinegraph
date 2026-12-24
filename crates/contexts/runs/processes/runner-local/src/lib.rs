// SPDX-License-Identifier: Apache-2.0
//! The local runner (local §1 to §6): one task that carries out every run of one server with its store and nothing else. It takes each occurrence that the store records for a live run, makes the machine's step for it, fires each timer whose instant came, hands out each attempt that a worker's `take` may be handed, and records each settlement that a worker's `settle` gives.
//!
//! [`LocalRunner::new`] gives two values: the [`LocalRunner`], which runs' application and the host's routes call, and the [`Task`], which the host spawns once, and which ends once every [`LocalRunner`] of it is dropped and it is idle. Each call of a [`LocalRunner`], [`Runner::carry_out`](runner::Runner::carry_out) among them, puts what it asks on the task's one queue, and [`LocalRunner::take`] and [`LocalRunner::settle`] wait for its answer. The task alone writes what the runner writes: it does one thing of its queue at a time, each awaited whole, so no two of its writes meet, and it gives the thread back to the runtime after each, so that it never holds the runtime from the server's other tasks.
//!
//! **A run goes on one step at a time, and is in the queue once.** Each occurrence that the store records for a live run is taken in the order of its number (local §2): the task makes one step of a run, and puts the run at the back of its queue where one is still to be taken, so that the steps of two runs wait for nothing of each other. A server that starts puts each live run of its store in the queue (local §6), and fires each timer whose instant came while no server ran.
//!
//! **What the task holds of a run.** It holds in memory the record and the state of as many as [`RUNS_HELD`] runs, the least recently gone on with dropped, as [`RUNS_HELD`] says. A run's revision's graph is read from the [`CheckedGraphs`](starting::CheckedGraphs) that the host hands it, the map that a start reads.
//!
//! **What the store answers.** A write that the store refuses because the run ended drops the run; a step refused as not the next, or as made from another record, drops what the task holds of the run, which it reads again at the back of the queue; and a hand-out that is refused is left out of the reply. Where the store did not serve the call, the run is tried again when the task next wakes, at most [`TRIED_AGAIN`] later. Where a step cannot be made (local §7): the store cannot read back what it holds of the run, its record holds a part that this build cannot read, its revision's graph is kept nowhere or is not the revision that it was kept as, the machine refuses the occurrence or the step's write cannot be made from the run's two records, or this build's check refuses the run's revision, the run is not stepped and none of its attempts is handed out; what is recorded for it stays; the server says so in one line at `error`, which names the space, the run and the case, and nothing that the run holds (security §4); and it is looked at again when a server starts.
//!
//! **What wakes the task.** It waits on its queue and on the server's clock, through [`Clock::until`](runner::Clock::until), for the earliest of: the next timer's instant, the instant at which the next attempt that a held `take` asks for may start, the end of each held `take`'s wait, and the instant at which a run that the store did not serve is tried again. [`LocalRunner::idle`] says when it is idle, with that instant.
//!
//! **A job holds what the record keeps.** A job is made at its hand-out from the attempt as the step that asked for it wrote it, with no read of the run's graph: it names no connection, since no graph that the check makes names one. Its trace is made at each hand-out, and kept nowhere (worker §2).

mod handle;
mod held;
mod jobs;
mod recording;
mod refused;
mod stepping;
mod task;

use std::num::NonZeroUsize;
use std::time::Duration;

pub use handle::LocalRunner;
pub use task::Task;

/// How many runs the task holds in memory, each with its record and its state, the least recently gone on with dropped. A run that it does not hold is read again when it is next gone on with: for a hand-out, one read of the record's parts, each read and written again by the record's reader; for a step, that and one read of the run's occurrences, each taken one applied again by the machine for the state, and a read of the run's revision's graph, which the map of checked graphs most often holds.
pub const RUNS_HELD: NonZeroUsize = NonZeroUsize::MIN.saturating_add(999);

/// How long after a call that the store did not serve the task tries again: a run's step, a timer's firing, or the list of live runs that a server starts with.
pub const TRIED_AGAIN: Duration = Duration::from_mins(1);
