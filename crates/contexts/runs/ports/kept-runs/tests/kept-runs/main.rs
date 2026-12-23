// SPDX-License-Identifier: Apache-2.0
//! The port's suite against an adapter that keeps to it and adapters that do not.

extern crate access as kinegraph_access;
extern crate graphs as kinegraph_graphs;
extern crate runs as kinegraph_runs;

#[cfg(test)]
mod keeping;
mod suite;
