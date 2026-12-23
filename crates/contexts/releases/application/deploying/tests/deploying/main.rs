// SPDX-License-Identifier: Apache-2.0
//! What releases' use cases answer each call's body, over the port's adapter in memory: a space's workflows in pages, and one revision as it was kept (API §5, §7.2).

extern crate access as kinegraph_access;
extern crate deployments as kinegraph_deployments;
extern crate graphs as kinegraph_graphs;
extern crate kept_deployments as kinegraph_kept_deployments;
extern crate releases as kinegraph_releases;

#[cfg(test)]
mod deploy;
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
use graphs::{Digest, WorkflowName};
#[cfg(test)]
use kept_deployments::{Deployment, KeptDeployments};
#[cfg(test)]
use serde_json::{Map, Value, json};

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

/// Returns the manifest of the effect `shop.pay@1`.
#[cfg(test)]
fn pay() -> Value {
    effect("shop.pay", "1")
}

/// Returns the manifest of the effect `kind` at `version`.
#[cfg(test)]
fn effect(kind: &str, version: &str) -> Value {
    json!({
        "manifest": 1,
        "kind": kind,
        "version": version,
        "shape": "effect",
        "description": "Pay an order.",
        "config": {"type": "object", "additionalProperties": false},
        "ports": {"main": {"schema": {"type": "object"}}}
    })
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

/// Returns the digest of deployments §1 of a revision whose document is `document` and whose manifests are `manifests`, worked out here apart from the crate.
#[cfg(test)]
fn named(document: &Value, manifests: &[Value]) -> Digest {
    let text = |manifest: &Value, member: &str| {
        (manifest.get(member).and_then(Value::as_str))
            .unwrap_or_default()
            .to_owned()
    };
    let kinds: Map<String, Value> = (manifests.iter())
        .map(|manifest| {
            (
                format!("{}@{}", text(manifest, "kind"), text(manifest, "version")),
                Value::String(check::digest(manifest).as_str().to_owned()),
            )
        })
        .collect();
    check::digest(&json!({"document": check::digest(document).as_str(), "kinds": kinds}))
}

/// Returns a revision of the workflow `name` as it is kept, whose texts are `document` and `manifests`, under the digest of deployments §1 that they make; where a text is not JSON, under the digest of the document's text, since no digest of §1 is made of it.
#[cfg(test)]
fn kept(name: &str, document: &str, manifests: &[&str]) -> Kept {
    let read = |text: &str| serde_json::from_str::<Value>(text).ok();
    let values = (manifests.iter())
        .map(|manifest| read(manifest))
        .collect::<Option<Vec<_>>>();
    let digest = match (read(document), values) {
        (Some(document), Some(manifests)) => named(&document, &manifests),
        (None, _) | (_, None) => check::digest(&Value::String(document.to_owned())),
    };
    Kept {
        workflow: WorkflowName::written(name).unwrap(),
        digest,
        document: document.to_owned(),
        manifests: (manifests.iter())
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
