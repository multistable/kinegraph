// SPDX-License-Identifier: Apache-2.0
//! The port's writes, a step's and a hand-out's, which are what their records ask for by their types, each made of a run of the runners' thin workflow started and stepped once (`kept-runs`' `stepped.rs`, included by its path); an attempt's first limit as it waits, as it is handed out and at a beat, the word that a store writes for each limit, and the two read back (`limits.rs`); how far a run came and what is marked of an attempt, by which a write is judged (`standing.rs`); an instant written so that its bytes compare as the instants do (`instants.rs`); and its suite against an adapter that keeps to the port and adapters that do not, each of which keeps a run's start and record in the adapter in memory of `kept-runs`' tests (its `keeping.rs`, included by its path as `records`).

extern crate access as kinegraph_access;
extern crate graphs as kinegraph_graphs;
extern crate kept_runs as kinegraph_kept_runs;
extern crate runs as kinegraph_runs;

#[cfg(test)]
mod instants;
#[cfg(test)]
mod keeping;
#[cfg(test)]
mod limits;
#[cfg(test)]
mod next;
#[cfg(test)]
#[path = "../../../kept-runs/tests/kept-runs/keeping.rs"]
#[expect(
    dead_code,
    reason = "these tests keep records through it with none of its faults"
)]
mod records;
#[cfg(test)]
mod refusals;
#[cfg(test)]
mod standing;
#[cfg(test)]
#[path = "../../../kept-runs/tests/kept-runs/stepped.rs"]
mod stepped;
mod suite;
