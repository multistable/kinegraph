// SPDX-License-Identifier: Apache-2.0
//! The port's suite against an adapter that keeps to it and adapters that do not, what the revisions that it keeps make, and what runs a future at once.

extern crate access as kinegraph_access;
extern crate deployments as kinegraph_deployments;
extern crate graphs as kinegraph_graphs;
extern crate releases as kinegraph_releases;

mod at_once;
#[cfg(test)]
mod keeping;
mod made;
mod suite;
