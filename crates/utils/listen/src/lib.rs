// SPDX-License-Identifier: Apache-2.0
//! An HTTP/1.1 listener that holds every caller to the bounds its user gives it.
//!
//! It is the accept loop, the reading off of a call's body, and the stop with its drain. What answers a call is its user's ([`Answers`]), as is each bound ([`Bounds`]), so it names no route, no status and no header of its user's.
//!
//! It does not check the host that a call names. A page of any site can have a browser call a listener on the browser's own machine, under a name that the site chose, and read the answer. That gives nothing away while every answer is for everyone. The check comes with the first route that reads or changes state.

mod accept;
mod body;
mod bounds;
mod race;

pub use accept::{Answers, Phase, Phases, Stop, run};
pub use body::{Cut, read_off};
pub use bounds::Bounds;
