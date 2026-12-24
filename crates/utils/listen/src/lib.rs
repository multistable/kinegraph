// SPDX-License-Identifier: Apache-2.0
//! An HTTP/1.1 listener that holds every caller to the bounds its user gives it.
//!
//! It is the accept loop, the reading of a call's body, whole or off, the stop with its drain, and the places of the requests that a server holds open ([`Holds`]). What answers a call is its user's ([`Answers`]), as is each bound ([`Bounds`]), so it names no route, no status and no header of its user's.
//!
//! It does not check the host that a call names. Who may call, and from which page, is its user's to judge: the program's own is the origin rule of `docs/spec/api.md` §3, which refuses a page of another origin whatever name it reaches the listener by.

mod accept;
mod body;
mod bounds;
mod holds;
mod race;

pub use accept::{Answers, Phase, Phases, Stop, run};
pub use body::{Came, Cut, read_off, whole};
pub use bounds::Bounds;
pub use holds::{HeldOpen, Holds};
