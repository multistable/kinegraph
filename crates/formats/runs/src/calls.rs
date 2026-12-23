// SPDX-License-Identifier: Apache-2.0
//! The worker's three calls, `take`, `beat` and `settle`: the body of each, and what the engine answers (worker §3, API §7.1).
//!
//! Each body names the protocol's version and holds no member that its call does not take, as the server refuses such a member. Each reply may hold members that a worker does not know, and the worker reads past them (API §9); so each reply is read, as a worker reads it, past such a member, and a verdict that its type does not have is refused. A body is not read here. The calls are written so over HTTP; the Temporal runner hands the same attempt over and takes the same result or failure back by its own means (worker §5).

mod beat;
mod job;
mod settle;
mod take;
mod wait;

pub use beat::{Beat, BeatReply, BeatVerdict};
pub use job::{Job, SecretRead, Work};
pub use settle::{Settle, SettleReply, Settlement};
pub use take::{Take, TakeReply};
pub use wait::WaitSeconds;
