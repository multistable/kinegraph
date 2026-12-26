// SPDX-License-Identifier: Apache-2.0
//! The write of a live run's record, which is the next after its record and of its run by its type, and the port's suite against an adapter that keeps to it and adapters that do not.

extern crate access as kinegraph_access;
extern crate graphs as kinegraph_graphs;
extern crate runs as kinegraph_runs;

#[cfg(test)]
mod keeping;
#[cfg(test)]
mod next;
#[cfg(test)]
#[expect(
    dead_code,
    reason = "these tests read no step of a run, which the tests of `kept-live-runs` read"
)]
mod stepped;
mod suite;
