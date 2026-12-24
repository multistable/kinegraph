// SPDX-License-Identifier: Apache-2.0
//! The calls of runs that this build states: the worker's three, `take`, `beat` and `settle`, and two that a client makes, `start` and `read` (API §7.1). Of each, the body, and what the engine answers; and three members that bodies hold, a request's [`WaitSeconds`], which `take` and `read` take, how many jobs `take` asks for, [`MaxJobs`], and a run's [`Labels`], which `start` carries.
//!
//! A worker's body names the protocol's version and holds no member that its call does not take, as the server refuses such a member. Each reply may hold members that a worker does not know, and the worker reads past them (API §9); so each reply is read, as a worker reads it, past such a member, and a verdict that its type does not have is refused. A worker's body is not read here; a client's is read as a server reads it, and its reply is written. The calls are written so over HTTP; the Temporal runner hands the same attempt over and takes the same result or failure back by its own means (worker §5).

mod beat;
mod job;
mod labels;
mod max_jobs;
mod read;
mod settle;
mod start;
mod take;
mod wait;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};

pub use beat::{Beat, BeatReply, BeatVerdict};
pub use job::{Job, SecretRead, Work};
pub use labels::{LabelName, Labels, NotALabelName};
pub use max_jobs::MaxJobs;
pub use read::{NotYetWritten, Read, ReadReply, Unwritten};
pub use settle::{Settle, SettleReply, Settlement};
pub use start::{Start, StartReply, StartVerdict};
pub use take::{Take, TakeReply};
pub use wait::WaitSeconds;

/// Reads a member of a client's body that is there as its value, so that null is refused where the member's type refuses it, as a member that is left out is never written as null (API §1).
fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(deserializer).map(Some)
}

/// Reads a whole number of a client's body that is there as its value, as [`present`] does, and as the whole number where it is written with a zero fraction (types §2.6).
fn present_whole<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    number::read_whole(deserializer).map(Some)
}
