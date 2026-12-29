// SPDX-License-Identifier: Apache-2.0
//! The port's suite against an adapter that keeps to it and adapters that do not, and what the revisions that it keeps make; what a store keeps as texts, a digest and the lists of what differs; and the refusal of a keep that a read's makes.

extern crate access as kinegraph_access;
extern crate deployments as kinegraph_deployments;
extern crate graphs as kinegraph_graphs;
extern crate releases as kinegraph_releases;

#[cfg(test)]
#[expect(
    dead_code,
    reason = "the port's own tests keep through the suite, and `deploy` is for its callers' tests"
)]
mod keeping;
mod made;
#[cfg(test)]
mod refusals;
mod suite;
#[cfg(test)]
mod texts;
