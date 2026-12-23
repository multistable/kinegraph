// SPDX-License-Identifier: Apache-2.0
//! What releases' use cases answer each call's body, over the port's adapter in memory: a space's workflows in pages, and one revision as it was kept (API §5, §7.2).

extern crate access as kinegraph_access;
extern crate deployments as kinegraph_deployments;
extern crate graphs as kinegraph_graphs;
extern crate kept_deployments as kinegraph_kept_deployments;
extern crate releases as kinegraph_releases;

#[cfg(test)]
#[path = "../../../../ports/kept-deployments/tests/kept-deployments/keeping.rs"]
mod keeping;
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
use graphs::WorkflowName;
#[cfg(test)]
use kept_deployments::{Deployment, KeptDeployments};
#[cfg(test)]
use serde_json::{Value, json};

/// Returns the space `shop`.
#[cfg(test)]
fn shop() -> Space {
    "shop".parse().unwrap()
}

/// Returns the document of the workflow `name` whose transform gives `value`.
#[cfg(test)]
fn document(name: &str, value: &Value) -> Value {
    json!({
        "kinegraph": 1,
        "name": name,
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "make", "kind": "transform@1", "with": {"value": value}}
        ],
        "edges": [{"from": "start", "to": "make"}]
    })
}

/// Returns a revision of the workflow `name` as it is kept, whose texts are `document` and `manifests`, under the digest of `document`: what keeps the revisions judges nothing, so any digest will do.
#[cfg(test)]
fn kept(name: &str, document: &str, manifests: &[&str]) -> Kept {
    Kept {
        workflow: WorkflowName::written(name).unwrap(),
        digest: check::digest(&Value::String(document.to_owned())),
        document: document.to_owned(),
        manifests: manifests
            .iter()
            .map(|&manifest| manifest.to_owned())
            .collect(),
    }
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
