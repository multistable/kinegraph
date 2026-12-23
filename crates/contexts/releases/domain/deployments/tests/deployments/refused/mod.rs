// SPDX-License-Identifier: Apache-2.0
//! What a deployment refuses, by its first two stages (deployments §3, §8), and what it makes where neither refuses it: what each stage finds, and the values that both take.

#[cfg(test)]
mod alone;
#[cfg(test)]
mod given;
#[cfg(test)]
mod kept;

use check::{LockFile, Parsed, check, check_manifest, parse};
use graphs::{Finding, WorkflowName};
use kinegraph_deployments::{Given, Kept, Live, Stated, Unmade, deploy};
use releases::{AloneReason, GivenReason, Refusal};
use serde_json::{Value, json};

use crate::{document, pay, revision};

/// Returns `value`, written out and parsed by the check.
fn parsed(value: &Value) -> Parsed {
    parse(&value.to_string(), None).unwrap()
}

/// Returns what a deployment is given that states `documents` and gives `manifests`.
fn given(documents: &[Value], manifests: &[Value]) -> Given {
    Given {
        stated: documents
            .iter()
            .map(|document| Stated::Document(parsed(document)))
            .collect(),
        manifests: manifests.iter().map(parsed).collect(),
    }
}

/// Returns a workflow `workflow` stated by `revision`, a digest as text.
fn by_digest(workflow: &str, revision: &str) -> Stated {
    Stated::Revision {
        workflow: WorkflowName::written(workflow).unwrap(),
        revision: revision.to_owned(),
    }
}

/// Returns the revision of `document` beside `manifests`, as it is kept.
fn kept(document: &Value, manifests: &[Value]) -> Kept {
    let made = revision(document, manifests);
    Kept {
        workflow: made.workflow().clone(),
        digest: made.digest().clone(),
        document: document.to_string(),
        manifests: manifests.iter().map(Value::to_string).collect(),
    }
}

/// Returns the findings of the check of `document` beside a lock file of `manifests`, as a deployment's.
fn findings(document: &Value, manifests: &[Value]) -> Vec<Finding> {
    let lock_file = LockFile::of(
        manifests
            .iter()
            .map(|manifest| check_manifest(&parsed(manifest)).unwrap()),
    )
    .unwrap();
    let found = check(&parsed(document), &lock_file).unwrap_err();
    found.into_iter().map(Finding::from).collect()
}

/// Returns the manifest of `shop.pay@1` with no `description`, which the check refuses.
fn undescribed() -> Value {
    let mut manifest = pay("Pay an order.");
    manifest.as_object_mut().unwrap().remove("description");
    manifest
}

/// Returns the document of `name` with an edge to a node that it does not have, which the check refuses.
fn astray(name: &str) -> Value {
    let mut astray = document(name, &json!(1));
    astray["edges"]
        .as_array_mut()
        .unwrap()
        .push(json!({"from": "make", "to": "nowhere"}));
    astray
}

/// Returns the refusal at `given` of `reasons`.
fn at_given(reasons: Vec<GivenReason>) -> Result<(), Refusal> {
    Err(Refusal::Given { reasons })
}

/// Returns the refusal at `alone` of `reasons`.
fn at_alone(reasons: Vec<AloneReason>) -> Result<(), Refusal> {
    Err(Refusal::Alone { reasons })
}

/// Returns what `given` gives over an empty space with `kept` kept, with what is made left out: nothing, or its refusal. A revision kept astray fails the test that asks.
fn judged(given: &Given, kept: &[Kept]) -> Result<(), Refusal> {
    match deploy(given, &Live::default(), kept) {
        Ok(_) => Ok(()),
        Err(Unmade::Refused(refusal)) => Err(refusal),
        Err(
            astray @ Unmade::KeptAstray {
                workflow: _,
                revision: _,
            },
        ) => panic!("{astray:?}"),
    }
}

/// Returns the workflow named `name`, as a list of one.
fn one(name: &str) -> Vec<WorkflowName> {
    vec![WorkflowName::written(name).unwrap()]
}
