// SPDX-License-Identifier: Apache-2.0
//! What the calls of releases write, against API §7.2 and deployments §2, §6 and §7.

use serde_json::{Value, json};

use crate::values::{self, FIRST, SECOND, written};

/// A `deploy` writes each workflow in the way that it is stated, and leaves out the manifests that it does not give.
///
/// Scenario: a `deploy` that states one workflow by its document and gives no manifest, and one that also states a workflow by its name and a revision's text and gives one manifest, are written as JSON.
///
/// Expected behavior:
/// - the first is `workflows`, one item that holds the document under `document`, and no `manifests`;
/// - the second holds the document's item, then `name` and `revision` with the text as it was given, though it is written as no digest is, and the manifest under `manifests`.
#[test]
fn a_deploy_writes_each_workflow_as_it_is_stated() {
    let document = Value::Object(values::document());

    assert_eq!(
        written(&values::bare_deploy()),
        json!({"workflows": [{"document": document}]})
    );
    assert_eq!(
        written(&values::deploy()),
        json!({
            "workflows": [
                {"document": document},
                {"name": "orders", "revision": "sha256:NOT-A-DIGEST"},
            ],
            "manifests": [Value::Object(values::manifest())],
        })
    );
}

/// What a deployment answers is its number and its changes, each change named by `change`, and `differs` beside `changed` alone.
///
/// Scenario: what a deployment answers that changed one workflow and added another, what one answers that changed nothing, what one answers that changed one workflow in one node alone, and what one answers that changed one workflow in its `output` alone, are written as JSON.
///
/// Expected behavior:
/// - the first is the number 2 and two changes in the order given: `changed`, with `workflow`, `revision` and `differs` with its three lists, then `added`, with `workflow` and `revision` and no `differs`;
/// - the second is the number 1 and an empty list of changes;
/// - the third, of a change in one node alone, writes `differs` with all three lists, `fields` and `kinds` empty;
/// - the fourth, of a change in one field of the document alone, writes `differs` with all three lists, `nodes` and `kinds` empty.
#[test]
fn a_deployment_answers_its_number_and_its_changes() {
    assert_eq!(
        written(&values::deploy_reply()),
        json!({
            "number": 2,
            "changes": [
                {
                    "change": "changed",
                    "workflow": "orders",
                    "revision": SECOND,
                    "differs": {"nodes": ["refund"], "fields": ["edges"], "kinds": ["shop.refund@1"]},
                },
                {"change": "added", "workflow": "refunds", "revision": FIRST},
            ],
        })
    );
    assert_eq!(
        written(&values::unchanged_reply()),
        json!({"number": 1, "changes": []})
    );
    assert_eq!(
        written(&values::node_only_reply()),
        json!({
            "number": 1,
            "changes": [{
                "change": "changed",
                "workflow": "orders",
                "revision": FIRST,
                "differs": {"nodes": ["refund"], "fields": [], "kinds": []},
            }],
        })
    );
    assert_eq!(
        written(&values::field_only_reply()),
        json!({
            "number": 1,
            "changes": [{
                "change": "changed",
                "workflow": "orders",
                "revision": SECOND,
                "differs": {"nodes": [], "fields": ["output"], "kinds": []},
            }],
        })
    );
}

/// A `workflows` writes the list's two members where they are given, and its reply leaves out a revision and `next` where there are none.
///
/// Scenario: a `workflows` with neither member, one with both, what it answers with a retired workflow and a live one and more to follow, and what it answers with none, are written as JSON.
///
/// Expected behavior:
/// - the bare body is an empty object, and the full one holds `limit` 100 and `after`;
/// - the first reply holds the retired workflow by its name alone, the live one with its revision's digest, and `next`;
/// - the empty reply is `items`, empty, and no `next`.
#[test]
fn workflows_writes_a_list_and_leaves_out_what_is_not_there() {
    assert_eq!(written(&values::bare_workflows_body()), json!({}));
    assert_eq!(
        written(&values::workflows_body()),
        json!({"limit": 100, "after": "next-1"})
    );
    assert_eq!(
        written(&values::workflows_reply()),
        json!({
            "items": [{"name": "orders"}, {"name": "refunds", "revision": FIRST}],
            "next": "next-1",
        })
    );
    assert_eq!(
        written(&values::empty_workflows_reply()),
        json!({"items": []})
    );
}

/// A `revision` names a workflow and a digest, and is answered with the revision's document and manifests as they are kept.
///
/// Scenario: a `revision` of the workflow `refunds`, and what it answers for a revision with one manifest and for one with none, are written as JSON.
///
/// Expected behavior:
/// - the body is `workflow` and `revision`, the digest's text;
/// - the reply is the document under `document` and the manifest in `manifests`, each the object that it was given;
/// - with no manifest, `manifests` is still written, as an empty list.
#[test]
fn a_revision_is_asked_by_its_digest_and_answered_whole() {
    assert_eq!(
        written(&values::revision_body()),
        json!({"workflow": "refunds", "revision": FIRST})
    );
    assert_eq!(
        written(&values::revision_reply()),
        json!({
            "document": Value::Object(values::document()),
            "manifests": [Value::Object(values::manifest())],
        })
    );
    assert_eq!(
        written(&values::bare_revision_reply()),
        json!({"document": Value::Object(values::document()), "manifests": []})
    );
}
