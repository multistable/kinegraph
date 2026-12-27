// SPDX-License-Identifier: Apache-2.0
//! What the calls of releases write, against API §7.2 and deployments §2, §6 and §7.

use serde_json::{Value, json};

use crate::refusals::refusals;
use crate::values::{self, FIRST, SECOND, written};

/// A `deploy` writes each workflow in the way that it is stated, and leaves out what it does not give.
///
/// Scenario: a `deploy` that states one workflow by its document and gives nothing else, and one that also states a workflow by its name and a revision's text and gives one manifest, `prune`, a label and evidence, are written as JSON.
///
/// Expected behavior:
/// - the first is `workflows`, one item that holds the document under `document`, and no `manifests`, `prune`, `labels` or `evidence`;
/// - the second holds the document's item, then `name` and `revision` with the text as it was given, though it is written as no digest is, the manifest under `manifests`, `prune` true, the label under `labels` and the evidence under `evidence`.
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
            "prune": true,
            "labels": {"commit": "4fc4313"},
            "evidence": {"scenarios": [{"name": "refund", "passed": true}]},
        })
    );
}

/// A deployment read back is written with its number, who made it and when, whether it pruned, its labels where it has any, its evidence where it was given one, and its changes, a retired one with no revision (API §7.2).
///
/// Scenario: a deployment with labels, evidence and a change of each kind, one with no label, no evidence and no change, and one given evidence of no member, are written as JSON.
///
/// Expected behavior:
/// - the first holds every member, its changes `added` with its revision, `retired` with its workflow alone, and `changed` with `differs`;
/// - the second leaves out `labels` and `evidence`, and writes `prune` false and an empty list of changes;
/// - the third writes `evidence` as an empty object.
#[test]
fn a_deployment_read_back_writes_what_was_kept_and_leaves_out_what_it_has_none_of() {
    assert_eq!(
        values::deployment().map(|deployment| written(&deployment)),
        Some(json!({
            "number": 3,
            "made_by": "listed:ci",
            "made_at": "2026-12-27T09:30:00.5Z",
            "prune": true,
            "labels": {"commit": "4fc4313"},
            "evidence": {"scenarios": [{"name": "refund", "passed": true}]},
            "changes": [
                {"change": "added", "workflow": "invoices", "revision": FIRST},
                {"change": "retired", "workflow": "orders"},
                {
                    "change": "changed",
                    "workflow": "refunds",
                    "revision": SECOND,
                    "differs": {"nodes": [], "fields": ["output"], "kinds": []},
                },
            ],
        }))
    );
    let bare = json!({
        "number": 1,
        "made_by": "dev",
        "made_at": "2026-12-27T09:30:00.5Z",
        "prune": false,
        "changes": [],
    });
    assert_eq!(written(&values::bare_deployment()), bare);
    let mut with_empty = bare;
    with_empty["evidence"] = json!({});
    assert_eq!(written(&values::empty_evidence_deployment()), with_empty);
}

/// A plan is answered with the changes that its deployment would make, or with the refusal that it would get, each under its one member (API §7.2).
///
/// Scenario: a plan whose deployment would retire one workflow, and one whose deployment would be refused at its first stage, are written as JSON.
///
/// Expected behavior:
/// - the first is `changes` alone, with the retired workflow;
/// - the second is `refusal` alone, written as the refusal writes itself.
#[test]
fn a_plan_writes_its_changes_or_its_refusal() {
    assert_eq!(
        written(&values::plan_changes()),
        json!({"changes": [{"change": "retired", "workflow": "orders"}]})
    );
    let refusal = refusals().into_iter().next().unwrap();
    assert_eq!(
        written(&kinegraph_releases::PlanReply::Refusal {
            refusal: refusal.clone()
        }),
        json!({ "refusal": written(&refusal) })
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

/// A refusal writes its stage and then its reasons, each reason its name, `workflows` and what else it carries, in that order, and nothing that it leaves out.
///
/// Scenario: a refusal of each of the eleven reasons, under its own stage, is written as JSON text; and those of `manifest_refused` with no kind, and of `document_refused` with no workflow.
///
/// Expected behavior:
/// - each text is the expected one, its members in the order written here;
/// - each is `stage`, the stage's name, and `reasons`, one item with `reason`, its name in deployments §8, and `workflows`;
/// - beside them, `manifest_unasked` writes `kind`, `manifest_refused` `kind` and `finding`, `document_refused` `finding`, and the finding its `at`, its `rule` and its `message`;
/// - the two with what they leave out write an empty `workflows`, and no `kind`.
#[test]
fn a_refusal_writes_its_stage_and_each_reason_as_the_page_names_them() {
    let found =
        json!({"at": "/nodes", "rule": "wrong_form", "message": "Give `nodes` a list of nodes."});
    let refused = |stage: &str, reason: Value| json!({"stage": stage, "reasons": [reason]});
    let expected = [
        refused(
            "given",
            json!({"reason": "name_twice", "workflows": ["refund"]}),
        ),
        refused(
            "given",
            json!({"reason": "digest_unknown", "workflows": ["refund"]}),
        ),
        refused(
            "given",
            json!({"reason": "manifest_unasked", "workflows": [], "kind": "shop.refund@1"}),
        ),
        refused(
            "given",
            json!({"reason": "manifest_refused", "workflows": [], "kind": "shop.refund@1", "finding": found}),
        ),
        refused(
            "given",
            json!({"reason": "manifest_refused", "workflows": [], "finding": found}),
        ),
        refused(
            "alone",
            json!({"reason": "document_refused", "workflows": ["refund"], "finding": found}),
        ),
        refused(
            "alone",
            json!({"reason": "document_refused", "workflows": [], "finding": found}),
        ),
        refused(
            "alone",
            json!({"reason": "placeholder", "workflows": ["refund"]}),
        ),
        refused(
            "together",
            json!({"reason": "callee_not_live", "workflows": ["caller", "callee"]}),
        ),
        refused(
            "together",
            json!({"reason": "caller_unfit", "workflows": ["caller", "callee"]}),
        ),
        refused(
            "together",
            json!({"reason": "call_port_cap", "workflows": ["caller"]}),
        ),
        refused(
            "together",
            json!({"reason": "call_cycle", "workflows": ["caller", "callee"]}),
        ),
        refused(
            "together",
            json!({"reason": "slug_twice", "workflows": ["caller", "callee"]}),
        ),
    ];

    let refusals: Vec<String> = (refusals().iter())
        .map(|refusal| serde_json::to_string(refusal).unwrap_or_default())
        .collect();

    assert_eq!(
        refusals,
        expected.iter().map(Value::to_string).collect::<Vec<_>>()
    );
}
