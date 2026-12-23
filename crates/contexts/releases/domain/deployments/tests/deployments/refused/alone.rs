// SPDX-License-Identifier: Apache-2.0
//! The second stage, `alone`: each document checked beside its manifests (deployments §3, §8), and what a deployment makes where it passes.

use check::{LockFile, check, parse};
use graphs::WorkflowName;
use kinegraph_deployments::{Given, Live, Revision, Stated, deploy, make};
use releases::{AloneReason, Refusal};
use serde_json::{Value, json};

use super::{astray, at_alone, by_digest, findings, given, judged, kept, one, undescribed};
use crate::{document, pay, paying, revision};

/// Each finding of a document that the check refuses is `document_refused`, by the workflows' names, a document whose name cannot be read after those whose name can, each document's as the check orders them.
///
/// Scenario: a deployment states, in order, `zeta`, a document with no `name`, `alpha` and a document whose `name` is a number, each with an edge to a node that it does not have, and `beta`, which the check takes.
///
/// Expected behavior:
/// - it is refused at `alone` with the findings of `alpha`, then of `zeta`, each about its workflow, then of the one with no name and then of the one whose name is a number, in the order given, each about none.
#[test]
fn each_finding_of_a_document_is_document_refused_by_the_workflows_names() {
    let mut nameless = astray("nameless");
    nameless.as_object_mut().unwrap().remove("name");
    let mut numbered = astray("numbered");
    numbered["name"] = json!(5);
    let stated = given(
        &[
            astray("zeta"),
            nameless.clone(),
            astray("alpha"),
            numbered.clone(),
            document("beta", &json!(1)),
        ],
        &[],
    );
    let refused_as = |document: &Value, workflows: &[WorkflowName]| {
        (findings(document, &[]).into_iter())
            .map(|finding| AloneReason::DocumentRefused {
                workflows: workflows.to_vec(),
                finding,
            })
            .collect::<Vec<_>>()
    };

    let refused = judged(&stated, &[]);

    assert_ne!(refused_as(&nameless, &[]), refused_as(&numbered, &[]));
    assert_eq!(
        refused,
        at_alone(
            [
                refused_as(&astray("alpha"), &one("alpha")),
                refused_as(&astray("zeta"), &one("zeta")),
                refused_as(&nameless, &[]),
                refused_as(&numbered, &[]),
            ]
            .concat()
        )
    );
}

/// A kind that a document names and that no manifest was given for is `document_refused`, at the node that names it (deployments §8, item 5).
///
/// Scenario: a deployment states a document that names `shop.pay@1`, and gives no manifest.
///
/// Expected behavior:
/// - it is refused at `alone` with `document_refused` of `refunds`, at the node's `kind`.
#[test]
fn a_kind_with_no_manifest_given_is_document_refused() {
    let refused = judged(&given(&[paying("refunds", &json!(1))], &[]), &[]);

    let at: Vec<String> = match &refused {
        Err(Refusal::Alone { reasons }) => (reasons.iter())
            .map(|reason| match reason {
                AloneReason::DocumentRefused { workflows, finding } => {
                    format!(
                        "{}{}",
                        workflows.first().map_or("", |name| name.as_str()),
                        finding.at
                    )
                }
                AloneReason::Placeholder { workflows: _ } => String::new(),
            })
            .collect(),
        Ok(()) | Err(Refusal::Given { reasons: _ } | Refusal::Together { reasons: _ }) => {
            Vec::new()
        }
    };
    assert_eq!(at, ["refunds/nodes/2/kind"]);
}

/// A placeholder, and each kind whose work the third stage judges, is refused at `alone` as `document_refused`, since the check does not check it: this build finds no `placeholder` and judges no third stage, and passes none of them.
///
/// Scenario: four deployments each state a document with one node after `make` of `placeholder@1`, `call@1`, `on_call@1` and `on_webhook@1`.
///
/// Expected behavior:
/// - each is refused at `alone`, with `document_refused` of its workflow, at the node's `kind`, and a message that says that this build does not check it.
#[test]
fn a_placeholder_and_each_kind_of_the_third_stage_are_refused_at_alone() {
    for kind in ["placeholder@1", "call@1", "on_call@1", "on_webhook@1"] {
        let mut stated = document("refunds", &json!(1));
        stated["nodes"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id": "later", "kind": kind}));
        stated["edges"]
            .as_array_mut()
            .unwrap()
            .push(json!({"from": "make", "to": "later"}));

        let refused = judged(&given(std::slice::from_ref(&stated), &[]), &[]);

        let found = findings(&stated, &[]);
        assert!(
            (found.iter()).all(|finding| finding.at.to_string() == "/nodes/2/kind"
                && finding.message.contains("does not check")),
            "{kind}: {found:?}"
        );
        assert_eq!(
            refused,
            at_alone(
                (found.into_iter())
                    .map(|finding| AloneReason::DocumentRefused {
                        workflows: one("refunds"),
                        finding,
                    })
                    .collect()
            ),
            "{kind}"
        );
    }
}

/// A revision stated by its digest is checked again beside its own manifests, and made live as the one kept; a kept manifest that the check refuses now is left out, so its document is refused at the node that names its kind.
///
/// Scenario: a revision of `refunds` that names `shop.pay@1` is kept beside its manifest, and stated by its digest over an empty space; then the same, kept beside a manifest of `shop.pay@1` with no description; then that, stated beside a document of `audit` that names `shop.pay@1`, with a manifest of it that the check takes.
///
/// Expected behavior:
/// - the first is made: `refunds` is added, with the kept digest;
/// - the second is refused at `alone` with `document_refused` of `refunds`, at the node's `kind`;
/// - the third is refused so too, with no reason of `audit`: the manifest given is not the kept revision's.
#[test]
fn a_revision_stated_by_its_digest_is_checked_again_beside_its_own_manifests() {
    let paid = paying("refunds", &json!(1));
    let found = kept(&paid, &[pay("Pay an order.")]);
    let mut broken = found.clone();
    broken.manifests = vec![undescribed().to_string()];
    let stated = Given {
        stated: vec![by_digest("refunds", found.digest.as_str())],
        manifests: Vec::new(),
    };

    let mut beside = given(&[paying("audit", &json!(1))], &[pay("Pay an order.")]);
    beside.stated.extend(stated.stated.clone());

    let made = deploy(&stated, &Live::default(), std::slice::from_ref(&found));
    let refused = judged(&stated, std::slice::from_ref(&broken));
    let refused_beside = judged(&beside, &[broken]);

    assert_eq!(
        made.map(|made| made
            .live()
            .revisions()
            .map(|live| live.digest().clone())
            .collect::<Vec<_>>()),
        Ok(vec![found.digest.clone()])
    );
    let expected = at_alone(
        (findings(&paid, &[]).into_iter())
            .map(|finding| AloneReason::DocumentRefused {
                workflows: one("refunds"),
                finding,
            })
            .collect(),
    );
    assert_eq!(refused, expected);
    assert_eq!(refused_beside, expected);
}

/// A kept revision is parsed again from its texts: a document that the parse refuses now is `document_refused` with the parse's findings, and a manifest that the parse refuses now is left out, so its document is refused at the node that names its kind.
///
/// Scenario: a revision of `refunds` is kept with a document that names `name` twice, and one of `audit`, which names `shop.pay@1`, with a manifest that is no JSON; both are stated by their digests.
///
/// Expected behavior:
/// - it is refused at `alone` with `document_refused` of `audit` at the node's `kind`, then of `refunds` with each finding of the parse of its text.
#[test]
fn a_kept_text_that_the_parse_refuses_now_is_refused_at_alone() {
    let mut twice = kept(&document("refunds", &json!(1)), &[]);
    twice.document = twice.document.replacen('{', r#"{"name":"refunds","#, 1);
    let mut unparsed = kept(&paying("audit", &json!(1)), &[pay("Pay an order.")]);
    unparsed.manifests = vec!["{\"manifest\": 1,".to_owned()];
    let stated = Given {
        stated: vec![
            by_digest("refunds", twice.digest.as_str()),
            by_digest("audit", unparsed.digest.as_str()),
        ],
        manifests: Vec::new(),
    };
    let parsed_as = parse(&twice.document, None).unwrap_err();

    let refused = judged(&stated, &[twice, unparsed]);

    assert_ne!(parsed_as.len(), 0);
    let mut reasons: Vec<AloneReason> = (findings(&paying("audit", &json!(1)), &[]).into_iter())
        .map(|finding| AloneReason::DocumentRefused {
            workflows: one("audit"),
            finding,
        })
        .collect();
    reasons.extend(
        parsed_as
            .into_iter()
            .map(|finding| AloneReason::DocumentRefused {
                workflows: one("refunds"),
                finding,
            }),
    );
    assert_eq!(refused, at_alone(reasons));
}

/// A deployment that neither stage refuses makes what `make` makes of its revisions over the same space.
///
/// Scenario: over a space where `orders` is live, a deployment states `refunds`, which names `shop.pay@1`, beside its manifest, and `orders` changed.
///
/// Expected behavior:
/// - it makes exactly what `make` makes of the two revisions, each checked beside the manifest given.
#[test]
fn a_deployment_that_passes_makes_what_make_makes() {
    let space = Live::new([revision(&document("orders", &json!(1)), &[])]);
    let manifests = [pay("Pay an order.")];
    let stated = given(
        &[paying("refunds", &json!(1)), document("orders", &json!(2))],
        &manifests,
    );
    let revisions: Vec<Revision> = vec![
        revision(&paying("refunds", &json!(1)), &manifests),
        revision(&document("orders", &json!(2)), &manifests),
    ];

    let made = deploy(&stated, &space, &[]);

    assert_eq!(made, Ok(make(&space, revisions)));
}

/// A deployment's finding of a document has no file, line or column, though the check read the document as a file's text (types §3, deployments §2).
///
/// Scenario: a deployment states `alpha`, which has an edge to a node that it does not have, parsed as the text of the file `flows/alpha.json`.
///
/// Expected behavior:
/// - the check of that text alone gives each finding a place in the file;
/// - the deployment is refused at `alone` with the findings of `alpha`, each with its `at` and its message and no place in a file.
#[test]
fn a_deployment_s_finding_of_a_document_has_no_place_in_a_file() {
    let text = astray("alpha").to_string();
    let as_a_file = parse(&text, Some("flows/alpha.json")).unwrap();
    let stated = Given {
        stated: vec![Stated::Document(as_a_file.clone())],
        manifests: Vec::new(),
    };

    let refused = judged(&stated, &[]);

    let placed = check(&as_a_file, &LockFile::empty()).unwrap_err();
    assert!(placed.iter().all(|finding| finding.location.is_some()));
    let reasons = (findings(&astray("alpha"), &[]).into_iter())
        .map(|finding| AloneReason::DocumentRefused {
            workflows: one("alpha"),
            finding,
        })
        .collect();
    assert_eq!(refused, at_alone(reasons));
}
