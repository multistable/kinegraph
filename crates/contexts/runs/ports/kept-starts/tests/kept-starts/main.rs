// SPDX-License-Identifier: Apache-2.0
//! The port's suite against an adapter of both ports that keeps to them, and adapters that do not; and the order of the port's list of the starts of pending runs.

extern crate access as kinegraph_access;
extern crate graphs as kinegraph_graphs;
extern crate kept_runs as kinegraph_kept_runs;
extern crate runs as kinegraph_runs;

#[cfg(test)]
mod keeping;
#[cfg(test)]
mod order;
#[cfg(test)]
#[path = "../../../kept-runs/tests/kept-runs/keeping.rs"]
#[expect(
    dead_code,
    reason = "these tests keep records through it with none of its faults"
)]
mod records;
mod suite;
