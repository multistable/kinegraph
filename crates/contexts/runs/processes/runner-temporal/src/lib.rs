// SPDX-License-Identifier: Apache-2.0
//! The Temporal runner (Temporal runner §1, §2, §3, §4, §5, §8, §10): the program that carries a run, `kinegraph.run`, on Temporal's library; the server's two activities, which read a written start back and write a run's record; the server's own worker of Temporal's, which carries both; the runner, which starts a written run's program, made from plain values with its serving, which connects by itself, serves and looks at the server's runs; and the runner's own values, the ids that it gives Temporal, what it issues for each command of a step and the trace of a job that it writes of its draw ([`trace_of_draw`]), what it takes of Temporal's outcome of an activity, and a value as it crosses Temporal, each a plain value of this crate.
//!
//! **The program** ([`PROGRAM`]) takes the object `{"space", "run"}` as its argument. It asks first for the reading of the run's written start ([`START_READ`]), which answers with the start, its instant, the revision's digest and what the runner saw of it, once the revision's graph is in the server's map of checked graphs. The program reads the graph from the map by the run's space and its revision's digest, and no graph crosses Temporal: a program that is carried on by a worker whose map does not hold the graph asks the server to load it, and fails its task, with no command in it, and Temporal hands the task again. Each step is the machine's, its first at the start's instant and each after it at the program's time as Temporal gives it as the program takes the occurrence; the program issues the step's commands in their order, and then, where the step changed the record, the record's write ([`RECORD_WRITE`]), which carries each part that changed after the last write known to be made, and which Temporal tries again until it is answered. It takes each occurrence in the order in which Temporal's library ends what it waits on. Once a step asks `finish`, it ends after its last write is answered; a write that the store answers as of a run that it keeps no more as live ends it at once. What it cannot take, an argument, a reading or an outcome that it cannot read, or an occurrence that the machine refuses, fails its task, with no command in it: Temporal hands the task again, and the run waits for a build that takes it.
//!
//! **The maker** ([`TemporalRunner::new`]) is handed plain values, what the server's settings say of the Temporal runner (`runs::ServerTemporal`), with the store, the deployments, the map of checked graphs, the waiters of held `read`s and the server's clock, and awaits nothing: it gives the runner and its **serving** ([`Serving`]), one future with its [`Stop`], and no type of Temporal's library stands in either. The serving connects by itself, trying again on the server's clock while it cannot; serves the server's queue through the server's worker; and **looks** at the server's runs at once and then every 5 minutes, starting the program of each start of a pending run (Temporal runner §8, the first row of its table). Until it connects, the runner answers each start as unavailable, and the start stays written.
//!
//! **The server's worker** ([`ServerWorker`]) takes the server's queue, carries each run's program and the server's two activities over the server's store, tells the waiters of held `read`s of each write of a record that it makes, and loads each graph that a program asks for. **The watcher** of a run's program is where the program tells each step that it makes, as a [`StepTold`]: its number and the commands that it issued for it, in their order; a worker made by [`ServerWorker::watched`] gives its programs one, and a test's driver watches. **The runner** ([`TemporalRunner`]) starts a written run's program, with Temporal's policies that refuse a second program of its id, live or ended, so that a start carried out twice counts once; a test of the crate's own makes one over a client of its own ([`TemporalRunner::over`]) and a worker of its own.
//!
//! **The ids.** A run's program's id is the space's name, `/` and the run's id ([`ProgramId`]). An activity's id is made from a key of the machine's, as the SHA-256 of its text in lower-case hexadecimal, as [`runs::hashed`] writes it ([`ActivityId::of_key`]); a write of the record's, from the step's number and the digits of the digest of the step's commands in their order, as [`check::digest`] gives it ([`ActivityId::record_write`]), so that a build that would issue a step's commands otherwise than a history holds makes another id (E1); and a write's or a reading's of a snapshot's piece, from the snapshot's number and the piece's ([`ActivityId::piece_write`], [`ActivityId::piece_read`]).
//!
//! **What is issued** ([`issued()`]). A `run` is an [`Activity`]: its id from the attempt's key; its type the kind as a node writes it, such as `shop.refund@1`; its queue that of the kind's namespace ([`Queues::of`]); both of its limits, before a worker starts it and once one has, the attempt's `timeout_seconds`; a heartbeat at most [`runs::LOST_AFTER`] apart ([`Activity::HEARTBEAT`]); one attempt of Temporal's ([`Activity::MAXIMUM_ATTEMPTS`]); and its one argument the job that a worker is handed, as [`runs::Job::handed_out`] makes it, without `deadline` ([`Activity::argument`]). A `run` of a mounted process's work asks Temporal for nothing, since this build mounts no program under it, as Temporal runner §6 says that one is: its attempt settles as failed with `attempt.no_runner` (errors §3.1), which the program takes next after what had ended before it ([`Issued::Settled`]). A `set_timer` is a timer until its instant, and a `finish` the program's end.
//!
//! **What is read of an activity's outcome** ([`read()`]). A completed activity's result, and an application failure's type, message, one detail, whether it is not to be tried again and its delay before a next try, are what the worker gave, which the machine judges. A worker names to Temporal's library one type for each kind and version that it carries, and the library fails at once a job of any other type that reaches it, as an application failure of the type `NotFoundError`, which is no error type: such a failure, read by its type alone, is `attempt.no_worker`, the failure that the engine makes where no worker that carries the kind and version was handed the attempt. A limit that ran out is the failure that the engine makes of an attempt past it, as the published language of runs writes it once ([`Timeout::failure`], [`runs::LimitFailure`]): `SCHEDULE_TO_START` as `attempt.no_worker`, `START_TO_CLOSE` as `attempt.timed_out`, and `HEARTBEAT` as `attempt.lost`. What cannot be read as a value or as a failure is [`Unread`], with its case, and the attempt is then failed as the engine fails it ([`taken`]): a result as `result.violated` and a failure as `failure.violated`, with the violation that says what was not read.
//!
//! **A value** crosses Temporal as one JSON text encoded as [`runs::JSON_PLAIN`] ([`Encoded`]): written in its canonical form ([`encoded()`]), handed to Temporal as one payload of a raw value ([`raw()`]), and read as one JSON text in which no object names a key twice and nothing nests deeper than 256 (temporal §10) ([`value_of`]).

mod begun;
mod crossing;
mod ended;
mod ids;
mod issued;
mod open;
mod outcomes;
mod program;
mod server;
mod serving;
mod tries;
mod untaken;
mod values;

use std::time::Duration;

pub use crossing::raw;
pub use ids::{ActivityId, ProgramId};
pub use issued::{Activity, Issued, Queues, issued, trace_of_draw};
pub use outcomes::{ApplicationFailure, Outcome, Timeout, read, taken};
pub use program::PROGRAM;
pub use server::{RECORD_WRITE, START_READ};
pub use serving::runner::TemporalRunner;
pub use serving::worker::{ServerWorker, StepTold, Stopped, WorkerRefused};
pub use serving::{NotAnAddress, Serving, Stop};
pub use values::{Encoded, Unread, encoded, one_value, value_of};

/// The longest wait before Temporal tries an activity of the server's own again, the wait doubling from a second at each try: a reading of a start, with its revision's graph, or a write of the record that the store, or what keeps the deployments, did not serve.
pub const TRIED_AGAIN: Duration = Duration::from_mins(1);
