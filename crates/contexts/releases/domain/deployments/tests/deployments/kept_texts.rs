// SPDX-License-Identifier: Apache-2.0
//! How a test keeps a revision: the digest of deployments §1 that a document and its manifests make, worked out apart from the crate, and the revision kept under it. It stands once, here, and deploying's tests include it by its path, naming this crate `kinegraph_deployments`.

use graphs::{Digest, WorkflowName};
use kinegraph_deployments::Kept;
use serde_json::{Map, Value, json};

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
