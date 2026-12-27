// SPDX-License-Identifier: Apache-2.0
//! What releases' use cases answer each call's body, over the port's adapter in memory: a deployment kept as its space's next, whole, a plan of one, a deployment read back by its number, a space's workflows in pages, and one revision as it was kept (deployments §5, §6; API §5, §7.2); and what they answer a start, a workflow's live revision, and a start or a run's step, a kept revision's checked graph.

extern crate access as kinegraph_access;
extern crate deployments as kinegraph_deployments;
extern crate graphs as kinegraph_graphs;
extern crate kept_deployments as kinegraph_kept_deployments;
extern crate releases as kinegraph_releases;

#[cfg(test)]
mod checked_graph;
#[cfg(test)]
mod deploy;
#[cfg(test)]
mod deployment;
#[cfg(test)]
mod judged_again;
#[cfg(test)]
#[path = "../../../../ports/kept-deployments/tests/kept-deployments/keeping.rs"]
mod keeping;
#[cfg(test)]
#[path = "../../../../domain/deployments/tests/deployments/kept_texts.rs"]
#[expect(
    dead_code,
    reason = "these tests keep a revision from texts that they write themselves, and none by `kept_written`"
)]
mod kept_texts;
#[cfg(test)]
mod kept_whole;
#[cfg(test)]
mod live_revision;
#[cfg(test)]
mod plan;
#[cfg(test)]
mod revision;
#[cfg(test)]
mod workflows;

#[cfg(test)]
use access::Space;
#[cfg(test)]
use kept_texts::{checked, document, effect, kept, named, pay, paying, refunds};
#[cfg(test)]
use serde_json::{Map, Value};

/// Returns the space `shop`.
#[cfg(test)]
fn shop() -> Space {
    "shop".parse().unwrap()
}

/// Returns the JSON object `value`.
#[cfg(test)]
fn object(value: Value) -> Map<String, Value> {
    serde_json::from_value(value).unwrap()
}
