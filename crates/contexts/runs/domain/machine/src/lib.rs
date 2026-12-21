// SPDX-License-Identifier: Apache-2.0
//! The machine's pure core, as `docs/spec/foundations.md` §2.2 and §2.3 state it: what a node's join comes to, the state of an edge, and how a firing's phase moves; and the keys that it makes, as `docs/spec/machine.md` §4 states them.
//!
//! An edge that reads a firing has a state once that firing has settled ([`edge_state`]), and a node's join judges once each of its in-edges has one ([`judge`]): by the table of the six joins, from those states alone (law L8). A firing's [`Phase`](runs::Phase) moves only forward ([`move_phase`]), from pending, through running or not, to one settled phase (law L3). Each key is the canonical form of the list of its parts ([`root_tag`], [`job_key`], [`attempt_key`], [`finish_key`]), so that two runners that take the same occurrences make the same keys. Everything here takes values and gives values: no clock, no random source and no network (law L1).

mod edge;
mod join;
mod keys;
mod phase;

pub use edge::{EdgeState, ErrorEdge, Port, edge_state};
pub use join::{Judgment, judge};
pub use keys::{attempt_key, finish_key, job_key, root_tag};
pub use phase::{NotForward, move_phase};
