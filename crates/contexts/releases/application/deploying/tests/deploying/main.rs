// SPDX-License-Identifier: Apache-2.0
//! What releases' use cases answer each call's body, over the port's adapter in memory: a deployment kept as its space's next, a space's workflows in pages, and one revision as it was kept (deployments §5; API §5, §7.2); and what they answer a start: a workflow's live revision, and a kept revision's checked graph.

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
#[path = "../../../../ports/kept-deployments/tests/kept-deployments/keeping.rs"]
mod keeping;
#[cfg(test)]
#[path = "../../../../domain/deployments/tests/deployments/kept_texts.rs"]
#[expect(
    dead_code,
    reason = "these tests keep a revision from texts that they write themselves, and none by `kept_written`, and parse a value only through `checked`, never by `parsed`"
)]
mod kept_texts;
#[cfg(test)]
mod live_revision;
#[cfg(test)]
mod revision;
#[cfg(test)]
mod workflows;

#[cfg(test)]
use access::Space;
#[cfg(test)]
use at_once::at_once;
#[cfg(test)]
use deployments::Kept;
#[cfg(test)]
use kept_deployments::{Deployment, KeptDeployments};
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

/// Keeps in `space` of `adapter` a deployment over the space's last that makes `revisions` live.
#[cfg(test)]
fn deploy(adapter: &impl KeptDeployments, space: &Space, revisions: &[Kept]) {
    let after = at_once(adapter.live(space)).unwrap().unwrap().last;
    let deployment = Deployment {
        after,
        live: revisions.to_vec(),
    };
    at_once(adapter.keep(space, &deployment)).unwrap().unwrap();
}
