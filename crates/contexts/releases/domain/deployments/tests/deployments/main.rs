// SPDX-License-Identifier: Apache-2.0
//! What a deployment refuses and what it makes, against `docs/spec/deployments.md` §1, §3, §5, §6 and §8: the reasons of its first two stages, a revision named by its digest, the changes that a deployment makes over what is live and what differs in each, and the laws D3 and D5 over generated documents and manifests.

#[cfg(test)]
mod differs;
#[cfg(test)]
mod kept_texts;
#[cfg(test)]
mod laws;
#[cfg(test)]
mod live;
#[cfg(test)]
mod made;
#[cfg(test)]
mod refused;
#[cfg(test)]
mod revisions;

#[cfg(test)]
use kept_texts::{checked, document, effect, kept_written, named, parsed, pay, paying, refunds};
#[cfg(test)]
use serde_json::{Value, json};

/// Returns the [`document`] of the workflow `name` with a node after `make` for each of `kinds`, each a kind and its version: the first named `k0`, the next `k1`, and so on.
#[cfg(test)]
fn naming(name: &str, value: &Value, kinds: &[(&str, &str)]) -> Value {
    let mut naming = document(name, value);
    for (index, (kind, version)) in kinds.iter().enumerate() {
        let id = format!("k{index}");
        naming["nodes"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id": id, "kind": format!("{kind}@{version}")}));
        naming["edges"]
            .as_array_mut()
            .unwrap()
            .push(json!({"from": "make", "to": id}));
    }
    naming
}

/// Returns the revision of `document`, written as `text`, checked beside a lock file of `manifests`.
#[cfg(test)]
fn written(text: &str, manifests: &[Value]) -> kinegraph_deployments::Revision {
    let lock = check::parse(&json!({"lock": 1, "kinds": manifests}).to_string(), None).unwrap();
    let lock_file = check::check_lock_file(&lock).unwrap();
    let parsed = check::parse(text, None).unwrap();
    let graph = check::check(&parsed, &lock_file).unwrap();
    kinegraph_deployments::Revision::new(graph, &parsed).unwrap()
}

/// Returns the revision of `document`, checked beside a lock file of `manifests`.
#[cfg(test)]
fn revision(document: &Value, manifests: &[Value]) -> kinegraph_deployments::Revision {
    written(&document.to_string(), manifests)
}
