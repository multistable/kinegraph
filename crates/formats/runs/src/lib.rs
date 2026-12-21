// SPDX-License-Identifier: Apache-2.0
//! The published language of runs: what a worker and the engine say to each other, a failure, a violation, and an instant.
//!
//! The types here are the source of the schema by which a worker's library in another language reads and writes the three calls that `docs/spec/worker.md` states, and of the forms that errors §1 gives a failure and a violation. A schema says what each member holds and in what form; whether an attempt that a call names was handed out, and what a result must pass, is the engine's to judge. Those are written and never read here.
//!
//! An [`Instant`] is read back as well as written, in the one form that the engine writes, so that what a runner stored is read as it was written.

mod calls;
mod failure;
mod instant;
mod violation;

pub use calls::{
    Beat, BeatReply, BeatVerdict, Job, SecretRead, Settle, SettleReply, Settlement, Take,
    TakeReply, Work,
};
pub use failure::Failure;
pub use instant::{Instant, NotAnInstant};
pub use violation::Violation;
