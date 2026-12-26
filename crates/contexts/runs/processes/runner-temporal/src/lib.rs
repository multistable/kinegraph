// SPDX-License-Identifier: Apache-2.0
//! The Temporal runner's own values (Temporal runner §2, §4, §5, §10): the ids that it gives Temporal, what it issues for each command of a step, what it takes of Temporal's outcome of an activity, and a value as it crosses Temporal. Each is a plain value of this crate, which names no library of Temporal's: what turns them into Temporal's calls is not here.
//!
//! **The ids.** A run's program's id is the space's name, `/` and the run's id ([`ProgramId`]). An activity's id is made from a key of the machine's, as the SHA-256 of its text in lower-case hexadecimal, as [`runs::hashed`] writes it ([`ActivityId::of_key`]); a write of the record's, from the step's number and the digits of the digest of the step's commands in their order, as [`check::digest`] gives it ([`ActivityId::record_write`]), so that a build that would issue a step's commands otherwise than a history holds makes another id (E1); and a write's or a reading's of a snapshot's piece, from the snapshot's number and the piece's ([`ActivityId::piece_write`], [`ActivityId::piece_read`]).
//!
//! **What is issued** ([`issued()`]). A `run` is an [`Activity`]: its id from the attempt's key; its type the kind as a node writes it, such as `shop.refund@1`; its queue that of the kind's namespace ([`Queues::of`]); both of its limits, before a worker starts it and once one has, the attempt's `timeout_seconds`; a heartbeat at most [`runs::LOST_AFTER`] apart ([`Activity::HEARTBEAT`]); one attempt of Temporal's ([`Activity::MAXIMUM_ATTEMPTS`]); and its one argument the job that a worker is handed, as [`runs::Job::handed_out`] makes it, without `deadline` ([`Activity::argument`]). A `set_timer` is a timer until its instant, and a `finish` the program's end.
//!
//! **What is taken of an activity's outcome** ([`settled()`]). A completed activity's result, and an application failure's type, message, one detail, whether it is not to be tried again and its delay before a next try, are what the worker gave, which the machine judges. A limit that ran out is the failure that the engine makes of an attempt past it, as the published language of runs writes it once ([`Timeout::failure`], [`runs::LimitFailure`]): `SCHEDULE_TO_START` as `attempt.no_worker`, `START_TO_CLOSE` as `attempt.timed_out`, and `HEARTBEAT` as `attempt.lost`. What cannot be read as a value or as a failure is [`Unread`], with its case.
//!
//! **A value** crosses Temporal as one JSON text encoded as [`JSON_PLAIN`] ([`Encoded`]): written in its canonical form ([`encoded()`]), and read from any JSON ([`value_of`]).

mod ids;
mod issued;
mod outcomes;
mod values;

pub use ids::{ActivityId, ProgramId};
pub use issued::{Activity, Issued, Queues, issued};
pub use outcomes::{ApplicationFailure, Outcome, Timeout, settled};
pub use values::{Encoded, JSON_PLAIN, Unread, encoded, value_of};
