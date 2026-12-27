// SPDX-License-Identifier: Apache-2.0
//! `plan` judges a body as `deploy` does, and answers the changes or the refusal that the deployment would get, keeping nothing (deployments §6; API §7.2).

use std::collections::BTreeSet;

use at_once::at_once;
use kinegraph_deploying::{NotDeployed, NotPlanned, plan};
use kinegraph_kept_deployments::{KeptDeployments, LiveKept};
use releases::{Deploy, DeployReply, PlanReply, StatedWorkflow};
use serde_json::{Value, json};

use crate::deploy::{body, by_digest, by_document, deployed, live};
use crate::keeping::{Fault, Keeping};
use crate::{document, kept, named, pay, paying, shop};

/// Returns what `plan` answers `body` in `shop` of `adapter`.
fn planned(adapter: &impl KeptDeployments, body: &Deploy) -> Result<PlanReply, NotPlanned> {
    at_once(plan(adapter, &shop(), body)).unwrap()
}

/// Returns whether a plan's answer is what the deployment given the same got: the same changes, the same refusal, or a fault of the server's own of both.
fn agree(
    planned: &Result<PlanReply, NotPlanned>,
    deployed: &Result<DeployReply, NotDeployed>,
) -> bool {
    match (planned, deployed) {
        (Ok(PlanReply::Changes { changes }), Ok(reply)) => *changes == reply.changes,
        (Ok(PlanReply::Refusal { refusal }), Err(NotDeployed::Refused(refused))) => {
            refusal == refused
        }
        (Err(NotPlanned::Unreadable), Err(NotDeployed::Unreadable))
        | (Err(NotPlanned::Unavailable), Err(NotDeployed::Unavailable)) => true,
        _ => false,
    }
}

/// D4, a plan is what is made: over a space as it stands, a plan shows the changes that the deployment given the same then makes, and its refusal is the one that that deployment gets.
///
/// Scenario: generated spaces, empty, with `orders` live, and with `orders` and `refunds` live; and generated bodies over each, every one of no workflow, one, or two in either order, from: `orders` that gives 1, `orders` that gives 2, `refunds`, `refunds` that names `shop.pay@1`, a document whose edge goes nowhere, `orders` by the digest of its live revision, and `orders` by a digest that names nothing kept; each with no manifest and with `shop.pay@1`'s, and each pruning and not. Over a fresh space each, the body is planned, and then deployed.
///
/// Expected behavior:
/// - for each, the plan's changes are the deployment's, or the plan's refusal is the deployment's;
/// - among them are plans of changes, of no change, refusals at each of the two stages, and retired workflows.
#[test]
fn a_plan_shows_the_changes_and_the_refusal_that_its_deployment_then_gets() {
    let orders = kept("orders", &document("orders", &json!(1)).to_string(), &[]);
    let refunds = kept("refunds", &document("refunds", &json!(1)).to_string(), &[]);
    let nothing = named(&document("orders", &json!(9)), &[]);
    let broken = json!({
        "kinegraph": 1,
        "name": "broken",
        "nodes": [{"id": "start", "kind": "on_start@1"}],
        "edges": [{"from": "start", "to": "nowhere"}]
    });
    let pool: Vec<StatedWorkflow> = vec![
        by_document(&document("orders", &json!(1))),
        by_document(&document("orders", &json!(2))),
        by_document(&document("refunds", &json!(1))),
        by_document(&paying("refunds", &json!(2))),
        by_document(&broken),
        by_digest("orders", &orders.digest),
        by_digest("orders", &nothing),
    ];
    let mut stated: Vec<Vec<StatedWorkflow>> = vec![Vec::new()];
    for one in &pool {
        stated.push(vec![one.clone()]);
        for other in &pool {
            stated.push(vec![one.clone(), other.clone()]);
        }
    }
    let spaces: [Vec<_>; 3] = [Vec::new(), vec![orders.clone()], vec![orders, refunds]];
    let mut seen = BTreeSet::new();

    for space in &spaces {
        for workflows in &stated {
            for manifests in [&[][..], &[pay("Pay an order.")][..]] {
                for prune in [None, Some(true)] {
                    let given = Deploy {
                        prune,
                        ..body(workflows.clone(), manifests)
                    };
                    let adapter = Keeping::default();
                    if !space.is_empty() {
                        adapter.deploy(&shop(), space);
                    }

                    let shown = planned(&adapter, &given);
                    let made = deployed(&adapter, &given);

                    assert!(
                        agree(&shown, &made),
                        "{given:?} over {space:?}: {shown:?}, {made:?}"
                    );
                    seen.extend(kinds(&shown));
                }
            }
        }
    }
    assert_eq!(
        seen,
        BTreeSet::from([
            Shown::Changes,
            Shown::NoChange,
            Shown::Retired,
            Shown::Given,
            Shown::Alone,
        ])
    );
}

/// A kind of answer that the plans of [`a_plan_shows_the_changes_and_the_refusal_that_its_deployment_then_gets`] showed, so that the test is known to judge each kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Shown {
    /// A plan of at least one change.
    Changes,
    /// A plan of no change.
    NoChange,
    /// A plan that retires a workflow.
    Retired,
    /// A refusal at the first stage.
    Given,
    /// A refusal at the second stage.
    Alone,
    /// A refusal at the third stage, which this build does not judge.
    Together,
}

/// Returns the kinds of answer that `shown` is.
fn kinds(shown: &Result<PlanReply, NotPlanned>) -> Vec<Shown> {
    match shown {
        Ok(PlanReply::Changes { changes }) => {
            let retires = (changes.iter())
                .any(|change| matches!(change, releases::Change::Retired { workflow: _ }));
            let mut kinds = vec![if changes.is_empty() {
                Shown::NoChange
            } else {
                Shown::Changes
            }];
            if retires {
                kinds.push(Shown::Retired);
            }
            kinds
        }
        Ok(PlanReply::Refusal { refusal }) => vec![match refusal {
            releases::Refusal::Given { reasons: _ } => Shown::Given,
            releases::Refusal::Alone { reasons: _ } => Shown::Alone,
            releases::Refusal::Together { reasons: _ } => Shown::Together,
        }],
        Err(_) => Vec::new(),
    }
}

/// A plan changes nothing and takes no number: what is live stays as it was, and the next deployment is numbered as though no plan was made.
///
/// Scenario: in `shop`, where `orders` is live under deployment 1, a pruning body that states `refunds` alone is planned twice; then it is deployed.
///
/// Expected behavior:
/// - each plan retires `orders` and adds `refunds`, and what is live after both is as it was before them;
/// - the deployment is numbered 2.
#[test]
fn a_plan_changes_nothing_and_takes_no_number() {
    let adapter = Keeping::default();
    adapter.deploy(
        &shop(),
        &[kept(
            "orders",
            &document("orders", &json!(1)).to_string(),
            &[],
        )],
    );
    let before: LiveKept = live(&adapter);
    let given = Deploy {
        prune: Some(true),
        ..body(vec![by_document(&document("refunds", &json!(1)))], &[])
    };

    let first = planned(&adapter, &given);
    let second = planned(&adapter, &given);
    let after = live(&adapter);
    let made = deployed(&adapter, &given).unwrap();

    let words = |shown: &Result<PlanReply, NotPlanned>| -> Vec<Value> {
        match shown {
            Ok(PlanReply::Changes { changes }) => (changes.iter())
                .map(|change| {
                    let written = serde_json::to_value(change).unwrap();
                    json!([written["change"], written["workflow"]])
                })
                .collect(),
            other => panic!("{other:?}"),
        }
    };
    let expected = vec![json!(["retired", "orders"]), json!(["added", "refunds"])];
    assert_eq!(
        (words(&first), words(&second)),
        (expected.clone(), expected)
    );
    assert_eq!(after, before);
    assert_eq!(made.number.get(), 2);
}

/// What keeps the deployments that does not serve a plan's reads, or cannot read what it holds, is said so; texts given back that are not the revision that they were kept as are a fault of the server's own.
///
/// Scenario: a plan of `orders` is asked of an adapter that is unavailable at every call, and of one that cannot read at every call; and in a space where `refunds` is live as the texts of a revision of `orders`, a plan states another document of `refunds`.
///
/// Expected behavior:
/// - `Unavailable`, `Unreadable` and `Unreadable`.
#[test]
fn a_plan_over_a_store_that_does_not_serve_or_cannot_read_is_said_so() {
    let given = body(vec![by_document(&document("orders", &json!(1)))], &[]);
    let astray = kinegraph_deployments::Kept {
        workflow: graphs::WorkflowName::written("refunds").unwrap(),
        ..kept("orders", &document("orders", &json!(1)).to_string(), &[])
    };
    let adapter = Keeping::default();
    adapter.deploy(&shop(), &[astray]);

    assert_eq!(
        planned(&Keeping::with(Fault::Unavailable), &given),
        Err(NotPlanned::Unavailable)
    );
    assert_eq!(
        planned(&Keeping::with(Fault::Unreadable), &given),
        Err(NotPlanned::Unreadable)
    );
    assert_eq!(
        planned(
            &adapter,
            &body(vec![by_document(&document("refunds", &json!(2)))], &[])
        ),
        Err(NotPlanned::Unreadable)
    );
}
