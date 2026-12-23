// SPDX-License-Identifier: Apache-2.0
//! The revisions that the suite keeps are named as deployments name them, so a deployment makes each again from its texts, where today's build takes them; and a space that the suite leaves takes a deployment that does not replace its revision whose texts today's parse refuses.

use std::slice;

use at_once::at_once;
use kinegraph_deployments::{Given, Kept, Live, Stated, Unmade, deploy};
use kinegraph_graphs::{Finding, Rule};
use kinegraph_kept_deployments::{KeptDeployments, suite};
use kinegraph_releases::{AloneReason, Change, Refusal};
use serde_json::json;

use crate::keeping::Keeping;

/// Returns what a deployment that states `kept` by its digest is given.
#[cfg(test)]
fn stated(kept: &Kept) -> Given {
    Given {
        stated: vec![Stated::Revision {
            workflow: kept.workflow.clone(),
            revision: kept.digest.as_str().to_owned(),
        }],
        manifests: Vec::new(),
    }
}

/// A revision that the suite left live, stated by its digest, is made again under that digest where today's build takes its texts, and refused with the parse's finding where today's parse refuses them: a build judges again whatever it reads back.
///
/// Scenario: the suite is run over an adapter that keeps in memory; then each revision live in its space after it, `orders`, `re-run` and `refunds`, whose document's text starts with U+FEFF, is stated by its digest over an empty space, beside the revision as it was read back.
///
/// Expected behavior:
/// - `orders` and `re-run` are each made, with the digest that it was kept by;
/// - `refunds` is refused at `alone` with `document_refused` of `refunds` for the parse's one finding, at the document's root, that its text starts with U+FEFF.
#[test]
fn a_revision_read_back_is_made_again_under_its_digest() {
    let keeping = Keeping::default();
    let (space, other) = ("shop".parse().unwrap(), "audit".parse().unwrap());
    assert_eq!(at_once(suite(&keeping, &space, &other)), Some(Ok(())));
    let live = at_once(keeping.live(&space)).unwrap().unwrap();
    let [orders, rerun, refunds] = live.revisions.as_slice() else {
        panic!("{live:?}")
    };

    let refused = deploy(&stated(refunds), &Live::default(), slice::from_ref(refunds));

    for kept in [orders, rerun] {
        let made = deploy(&stated(kept), &Live::default(), slice::from_ref(kept));
        assert_eq!(
            made.map(|made| made
                .revisions()
                .iter()
                .map(|revision| revision.digest().clone())
                .collect::<Vec<_>>()),
            Ok(vec![kept.digest.clone()]),
            "{}",
            kept.workflow.as_str()
        );
    }
    assert_eq!(
        refused.map(|_| ()),
        Err(Unmade::Refused(Refusal::Alone {
            reasons: vec![AloneReason::DocumentRefused {
                workflows: vec![refunds.workflow.clone()],
                finding: Finding {
                    at: "".parse().unwrap(),
                    location: None,
                    rule: Rule::NotJson,
                    message: "The file is not JSON: U+FEFF stands outside its texts in double quotes, where JSON writes only ASCII.".to_owned(),
                },
            }],
        }))
    );
}

/// A space that the suite leaves, whose live revision of `refunds` has texts that today's parse refuses, takes a deployment of `orders`: a live revision's texts are read only where a revision stated replaces it.
///
/// Scenario: the suite is run over an adapter that keeps in memory; then, over what is live in its space after it, `orders`, `re-run` and `refunds`, whose document's text starts with U+FEFF and whose manifest's text is no JSON, a deployment states a document of `orders` that gives 3.
///
/// Expected behavior:
/// - it makes one change, `orders` changed, and `re-run` and `refunds` stay live under the digests that they were kept under.
#[test]
fn a_space_the_suite_leaves_takes_a_deployment_of_orders() {
    let keeping = Keeping::default();
    let (space, other) = ("shop".parse().unwrap(), "audit".parse().unwrap());
    assert_eq!(at_once(suite(&keeping, &space, &other)), Some(Ok(())));
    let live = at_once(keeping.live(&space)).unwrap().unwrap();
    let orders = json!({
        "kinegraph": 1,
        "name": "orders",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "make", "kind": "transform@1", "with": {"value": 3}}
        ],
        "edges": [{"from": "start", "to": "make"}]
    });
    let given = Given {
        stated: vec![Stated::Document(
            check::parse(&orders.to_string(), None).unwrap(),
        )],
        manifests: Vec::new(),
    };

    let made = deploy(&given, &Live::read(&live.revisions), &live.revisions).unwrap();

    assert_eq!(
        (made.changes().iter())
            .map(|change| match change {
                Change::Added {
                    workflow,
                    revision: _,
                } => ("added", workflow.as_str().to_owned()),
                Change::Changed {
                    workflow,
                    revision: _,
                    differs: _,
                } => ("changed", workflow.as_str().to_owned()),
            })
            .collect::<Vec<_>>(),
        [("changed", "orders".to_owned())]
    );
    for kept in &live.revisions[1..] {
        assert_eq!(made.live().digest(&kept.workflow), Some(&kept.digest));
    }
    assert_eq!(
        (live.revisions[1..].iter())
            .map(|kept| kept.workflow.as_str())
            .collect::<Vec<_>>(),
        ["re-run", "refunds"]
    );
}
