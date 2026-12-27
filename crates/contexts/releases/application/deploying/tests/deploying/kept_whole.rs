// SPDX-License-Identifier: Apache-2.0
//! What `deploy` keeps of a deployment beside its revisions, read back whole by `deployment`: who made it, when, whether it pruned, its labels, its evidence and its changes; and what a pruning deployment retires (deployments §2, §5).

use at_once::at_once;
use graphs::WorkflowName;
use kinegraph_deploying::workflows;
use releases::{Change, Deploy, DeployReply, Workflow, WorkflowsBody};
use serde_json::json;

use crate::deploy::{MADE_BY, body, by_document, deployed, live, made_at, number, read_back};
use crate::keeping::Keeping;
use crate::{document, named, object, shop};

/// A deployment is kept whole: who made it, when, whether it pruned, its labels, its evidence and its changes, read back by its number; evidence of no member is kept as given, and a deployment given none is kept with none (deployments §5).
///
/// Scenario: in an empty `shop`, a deployment of `orders` is made with the label `commit` and evidence that holds a list of one object, a text past ASCII and a number with a fraction; a second states `orders` again, with evidence of no member; a third, with neither.
///
/// Expected behavior:
/// - the first is read back under 1 as it was made: by `listed:ci`, at the instant given, not pruning, with its label, its evidence equal as a value to what was given, and `orders` added;
/// - the second is read back under 2 with evidence of no member and no change; the third under 3 with no label and no evidence;
/// - no deployment is read back under 4.
#[test]
fn a_deployment_is_kept_with_who_made_it_when_its_labels_evidence_and_changes() {
    let adapter = Keeping::default();
    let orders = document("orders", &json!(1));
    let labels: releases::Labels = serde_json::from_value(json!({"commit": "4fc4313"})).unwrap();
    let evidence = object(
        json!({"scenarios": [{"name": "refund", "passed": true}], "note": "é 𝄞", "seconds": 0.25}),
    );
    let first = Deploy {
        labels: Some(labels.clone()),
        evidence: Some(evidence.clone()),
        ..body(vec![by_document(&orders)], &[])
    };
    let second = Deploy {
        evidence: Some(serde_json::Map::new()),
        ..body(vec![by_document(&orders)], &[])
    };

    let made = deployed(&adapter, &first).unwrap();
    deployed(&adapter, &second).unwrap();
    deployed(&adapter, &body(vec![by_document(&orders)], &[])).unwrap();

    assert_eq!(
        read_back(&adapter, 1),
        Some(releases::Deployment {
            number: number(1),
            made_by: MADE_BY.to_owned(),
            made_at: made_at(),
            prune: false,
            labels,
            evidence: Some(evidence),
            changes: made.changes,
        })
    );
    let second = read_back(&adapter, 2).unwrap();
    assert_eq!(
        (second.evidence, second.changes),
        (Some(serde_json::Map::new()), Vec::new())
    );
    let third = read_back(&adapter, 3).unwrap();
    assert_eq!((third.labels.is_empty(), third.evidence), (true, None));
    assert_eq!(read_back(&adapter, 4), None);
}

/// A pruning deployment retires each live workflow that it does not state: the workflow has no live revision after it, `workflows` lists it with none, and the deployment is kept as one that pruned, with its retired change.
///
/// Scenario: in `shop`, `orders` and `refunds` are deployed; then a pruning deployment states `refunds` alone; then the space's workflows are listed.
///
/// Expected behavior:
/// - the second is numbered 2, and its one change is `orders` retired;
/// - what is live after it is `refunds` alone;
/// - `workflows` lists `orders` with no revision, and `refunds` with its live one;
/// - the second is read back as one that pruned, with that change.
#[test]
fn a_pruning_deployment_retires_what_it_does_not_state_and_workflows_lists_it_with_none() {
    let adapter = Keeping::default();
    let refunds = document("refunds", &json!(1));
    let both = body(
        vec![
            by_document(&document("orders", &json!(1))),
            by_document(&refunds),
        ],
        &[],
    );
    deployed(&adapter, &both).unwrap();
    let pruning = Deploy {
        prune: Some(true),
        ..body(vec![by_document(&refunds)], &[])
    };

    let reply = deployed(&adapter, &pruning).unwrap();

    let retired = Change::Retired {
        workflow: WorkflowName::written("orders").unwrap(),
    };
    assert_eq!(
        reply,
        DeployReply {
            number: number(2),
            changes: vec![retired.clone()],
        }
    );
    assert_eq!(
        (live(&adapter).revisions.iter())
            .map(|kept| kept.workflow.as_str().to_owned())
            .collect::<Vec<_>>(),
        ["refunds"]
    );
    let listed = at_once(workflows(
        &adapter,
        &shop(),
        &WorkflowsBody {
            limit: None,
            after: None,
        },
    ))
    .unwrap()
    .unwrap();
    assert_eq!(
        listed.items,
        vec![
            Workflow {
                name: WorkflowName::written("orders").unwrap(),
                revision: None,
            },
            Workflow {
                name: WorkflowName::written("refunds").unwrap(),
                revision: Some(named(&refunds, &[])),
            },
        ]
    );
    let kept = read_back(&adapter, 2).unwrap();
    assert_eq!((kept.prune, kept.changes), (true, vec![retired]));
}
