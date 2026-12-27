// SPDX-License-Identifier: Apache-2.0
//! What `deploy` answers, against its published schema: a change of a later build is read by what its page says that such a change holds, its `change` and its `workflow`, with the revision that it names and none where it names none (deployments §7), and a change that is not in that form is still refused.

use serde_json::{Value, json};

use crate::schemas::complaints_of_at;

/// The file of `deploy`.
const DEPLOY: &str = "contracts/schemas/deploy.v1.json";

/// Returns whether the reply of `deploy` that its file states takes `value`.
///
/// # Panics
///
/// Where the schema cannot be read, so that a schema that is not there is never taken for one that refuses.
fn takes(value: &Value) -> bool {
    let complaints = complaints_of_at(DEPLOY, "DeployReply", value);
    assert!(complaints.is_ok(), "{complaints:?}");
    complaints == Ok(Vec::new())
}

/// Returns a reply of the deployment numbered 2 that made the one change `change`.
fn replied(change: &Value) -> Value {
    json!({"number": 2, "changes": [change]})
}

/// A change whose word this build does not make is read with its workflow, whether it names a revision or none, as deployments §7 says a reader takes it; one with no workflow, or with a revision that is no digest, is refused.
///
/// Scenario: replies of `deploy` that each made one change of the word `split`, which neither the pages nor this build give, as a later build may add a word: of `orders` with no revision, of `orders` with a revision that is a digest, of `orders` with a revision that is no digest, and with no workflow.
///
/// Expected behavior:
/// - the first two are taken by `$defs/DeployReply`;
/// - the last two are refused.
#[test]
fn a_later_change_is_read_with_its_workflow_and_the_revision_that_it_names_or_none() {
    let digest = format!("sha256:{}", "0".repeat(64));
    let taken = [
        json!({"change": "split", "workflow": "orders"}),
        json!({"change": "split", "workflow": "orders", "revision": digest}),
    ];
    let refused = [
        json!({"change": "split", "workflow": "orders", "revision": "sha256:NOT-A-DIGEST"}),
        json!({"change": "split"}),
    ];

    for change in taken {
        assert!(takes(&replied(&change)), "{change}");
    }
    for change in refused {
        assert!(!takes(&replied(&change)), "{change}");
    }
}
