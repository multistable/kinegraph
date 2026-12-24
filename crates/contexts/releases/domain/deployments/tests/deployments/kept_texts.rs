// SPDX-License-Identifier: Apache-2.0
//! How a test writes a revision's texts and keeps it: the documents and manifests that the tests write, the graph that the check makes of them, the digest of deployments §1 that a document and its manifests make, worked out apart from the crate, and the revision kept under it. It stands once, here, and the tests of the crates that read the deployments' domain include it by its path, naming this crate `kinegraph_deployments`.

use check::{Graph, LockFile, Parsed, check, check_manifest, parse};
use graphs::{Digest, Finding, WorkflowName};
use kinegraph_deployments::Kept;
use serde_json::{Map, Value, json};

/// Returns the manifest of the effect `kind` at `version`, of no configuration, described by `description`.
pub(crate) fn effect(kind: &str, version: &str, description: &str) -> Value {
    json!({
        "manifest": 1,
        "kind": kind,
        "version": version,
        "shape": "effect",
        "description": description,
        "config": {"type": "object", "additionalProperties": false},
        "ports": {"main": {"schema": {"type": "object"}}}
    })
}

/// Returns the manifest of the effect `shop.pay@1`, of no configuration, described by `description`.
pub(crate) fn pay(description: &str) -> Value {
    effect("shop.pay", "1", description)
}

/// Returns the document of the workflow `name`: a start, then a transform `make` that gives `value`.
pub(crate) fn document(name: &str, value: &Value) -> Value {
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

/// Returns the [`document`] of the workflow `name` with a node `pay` of `shop.pay@1` after `make`.
pub(crate) fn paying(name: &str, value: &Value) -> Value {
    let mut paying = document(name, value);
    paying["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id": "pay", "kind": "shop.pay@1"}));
    paying["edges"]
        .as_array_mut()
        .unwrap()
        .push(json!({"from": "make", "to": "pay"}));
    paying
}

/// Returns the document of `refunds`: a start, then a node `pay` of `shop.pay@1`.
pub(crate) fn refunds() -> Value {
    json!({
        "kinegraph": 1,
        "name": "refunds",
        "nodes": [{"id": "start", "kind": "on_start@1"}, {"id": "pay", "kind": "shop.pay@1"}],
        "edges": [{"from": "start", "to": "pay"}]
    })
}

/// Returns `value`, written out and parsed by the check.
pub(crate) fn parsed(value: &Value) -> Parsed {
    parse(&value.to_string(), None).unwrap()
}

/// Returns what the check gives of `document` beside a lock file of `manifests`, each of which it takes, each written out and parsed apart from the crates under test: the graph, or the check's findings.
pub(crate) fn checked(document: &Value, manifests: &[Value]) -> Result<Graph, Vec<Finding>> {
    let taken = (manifests.iter()).map(|manifest| check_manifest(&parsed(manifest)).unwrap());
    check(&parsed(document), &LockFile::of(taken).unwrap())
}

/// Returns the digest of deployments §1 of a revision whose document is `document` and whose manifests are `manifests`, worked out apart from the crate: the digest of an object of `document`'s digest and of each manifest's, by the kind and the version that it states, as a node writes them.
pub(crate) fn named(document: &Value, manifests: &[Value]) -> Digest {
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
pub(crate) fn kept(name: &str, document: &str, manifests: &[&str]) -> Kept {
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

/// Returns the revision of the workflow that `document` names as it is kept: [`kept`] of `document` and `manifests`, each written by `write`.
pub(crate) fn kept_written(
    document: &Value,
    manifests: &[Value],
    write: fn(&Value) -> String,
) -> Kept {
    let manifests: Vec<String> = manifests.iter().map(write).collect();
    kept(
        document["name"].as_str().unwrap(),
        &write(document),
        &manifests.iter().map(String::as_str).collect::<Vec<_>>(),
    )
}
