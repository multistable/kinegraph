// SPDX-License-Identifier: Apache-2.0
//! The local runner, as local §2, §3, §4 and §6 say, and as local §7's second paragraph says of a run whose step cannot be made: one task that carries out every run of one server with its store and nothing else. It takes each occurrence that the store records for a live run, makes the machine's step for it, fires each timer whose instant came, hands out each attempt that a worker's `take` may be handed, writes each `beat`, records each settlement that a worker's `settle` gives once the machine has judged it, and settles as failed each attempt that no worker ended by its limits.
//!
//! **What the task does not do.** It writes no snapshot, so a run goes on from every occurrence since its start (local §5), and it writes no ending of a run (local §7, first paragraph).
//!
//! [`LocalRunner::new`] gives two values: the [`LocalRunner`], through which a start is carried out and a worker's `take`, `beat` and `settle` are answered, and the [`Task`], which a host spawns once, and which ends once every [`LocalRunner`] of it is dropped and it is idle. Each call of a [`LocalRunner`], [`Runner::carry_out`](runner::Runner::carry_out) among them, puts what it asks on the task's one queue, and [`LocalRunner::take`], [`LocalRunner::beat`] and [`LocalRunner::settle`] wait for its answer. The task alone writes what the runner writes: it does one thing of its queue at a time, each awaited whole, so no two of its writes meet, and it gives the thread back to the runtime after each, so that it never holds the runtime from the server's other tasks.
//!
//! **A run goes on one step at a time, and is in the queue once.** Each occurrence that the store records for a live run is taken in the order of its number (local §2): the task makes one step of a run, and puts the run at the back of its queue where one is still to be taken, so that the steps of two runs wait for nothing of each other. A server that starts puts each live run of its store in the queue (local §6), and fires each timer whose instant came while no server ran.
//!
//! **What the task holds of a run.** It holds in memory the record and the state of as many as [`RUNS_HELD`] runs, the least recently gone on with dropped, as [`RUNS_HELD`] says. A run's revision's graph is read from the [`CheckedGraphs`](starting::CheckedGraphs) that it is handed, the map that a start reads.
//!
//! **What the store answers.** A write that the store refuses because the run ended drops the run; a step refused as not the next, or as made from another record, drops what the task holds of the run, which it reads again at the back of the queue; and a hand-out that is refused is left out of the reply. Where the store did not serve the call, the run is tried again when the task next wakes, at most [`TRIED_AGAIN`] later; a `take` of which no attempt is handed out because the store did not serve the read or a hand-out is answered that the runner is unavailable. Where a step cannot be made, or a hand-out (local §7): the store cannot read back what it holds of the run, its record holds a part that this build cannot read, or does not hold as waiting to be handed out an attempt that the store keeps as ready, its revision is kept nowhere, cannot be read back or is not the revision that it was kept as, the machine refuses the occurrence or the step's write cannot be made from the run's two records, or this build's check refuses the run's revision, the run is *set aside*: it is not stepped and none of its attempts is handed out, nor does it take the place of another run's attempt in a `take`; what is recorded for it stays; the server says so once, as it is set aside, in one line at `error`, which names the space, the run and the case, and nothing that the run holds (security §4); and a server that starts looks at it again. A `settle` of an attempt of a run that is set aside is unavailable, and nothing of it is recorded, until then. A `beat` that the store does not serve, or whose attempt it cannot read back, is unavailable, and the second is said at `error` at each such beat, naming the space, the SHA-256 of the attempt's key in lower-case hexadecimal and the case, and never the key as it is (security §4).
//!
//! **The limits of an attempt.** An attempt is lost 90 seconds after it was handed out or after its latest beat, times out at its deadline, and fails for want of a worker where none was handed it in its `timeout_seconds` (worker §4). Before it answers a `take`, a `settle` or a `beat` of an instant, the task settles as failed, with `attempt.lost`, `attempt.timed_out` or `attempt.no_worker`, each attempt whose first limit came at or before that instant, so that call, and each after it, at any instant, find the attempt ended, where its run is not set aside. Each is recorded as its run's next occurrence, with the server's clock (local §2), as a timer is that fires late. Of a run that is set aside, no limit is settled and a `settle` is unavailable, until a server starts and tries again. A server that starts settles so each attempt whose limit came while no server ran (local §6). Where the store does not serve the read of the limits, the task reads them again at most [`TRIED_AGAIN`] later, and until then, and until each failure that it gave is recorded, a `take`, a `settle` and a `beat` are `unavailable`. While what the store holds of the limits cannot be read back, every `take`, `settle` and `beat` is unavailable, until the store is mended: the task reads them again as it does where the store does not serve, and says so once at `error`, with no value in the line, and again only after a read of them answers. Where the store cannot read back what it holds of the run as it records one, the run is set aside, and a `beat` of the attempt is answered as the store answers it.
//!
//! **A settlement is judged before it is recorded.** The task judges a worker's settlement by the machine ([`machine::settled`]) against its run's revision's checked graph, after it has read the attempt and found it handed out and not ended, and records what that gives in one transaction: what was given where it passes, and else the failure that the engine makes of it, with its violation.
//!
//! **Work that no worker is handed.** The task holds no attempt at the server's own work and none of a mounted process: this build's check passes no kind of kinegraph's own that the server does (local §4) and no manifest that names a runner (manifest §1), so no step asks for either.
//!
//! **What wakes the task.** It waits on its queue and on the server's clock, through [`Clock::until`](runner::Clock::until), for the earliest of: the next timer's instant, the instant at which the next attempt's limit comes, as far as the task knows, the instant at which the next attempt that a held `take` asks for may start, the end of each held `take`'s wait, and the instant at which a run that the store did not serve is tried again. [`LocalRunner::idle`] says when it is idle, with that instant.
//!
//! **A job holds what the record keeps.** A job is made at its hand-out from the attempt as the step that asked for it wrote it, with no read of the run's graph: it names no connection, since no graph that the check makes names one. Its trace is made at each hand-out, and kept nowhere (worker §2).

mod handle;
mod held;
mod jobs;
mod limits;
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
