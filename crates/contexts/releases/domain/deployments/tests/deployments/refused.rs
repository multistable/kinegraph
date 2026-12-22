// SPDX-License-Identifier: Apache-2.0
//! What a deployment refuses, by its first two stages (deployments §3, §8), and what it makes where neither refuses it.

use check::{LockFile, Parsed, check, check_manifest, parse};
use graphs::{Finding, KindAndVersion, WorkflowName};
use kinegraph_deployments::{Given, Kept, Live, Revision, Stated, deploy, make};
use releases::{AloneReason, GivenReason, Refusal};
use serde_json::{Value, json};

use crate::{document, effect, naming, pay, paying, revision};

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
        workflow: WorkflowName(workflow.to_owned()),
        revision: revision.to_owned(),
    }
}

/// Returns the revision of `document` beside `manifests`, as it is kept.
fn kept(document: &Value, manifests: &[Value]) -> Kept {
    let made = revision(document, manifests);
    Kept {
        workflow: made.workflow().clone(),
        digest: made.digest().clone(),
        document: parsed(document),
        manifests: manifests.iter().map(parsed).collect(),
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

/// Returns what `given` gives over an empty space with `kept` kept, with what is made left out.
fn judged(given: &Given, kept: &[Kept]) -> Result<(), Refusal> {
    deploy(given, &Live::default(), kept).map(|_| ())
}

/// Returns the workflow named `name`, as a list of one.
fn one(name: &str) -> Vec<WorkflowName> {
    vec![WorkflowName(name.to_owned())]
}

/// Each name that two of the workflows stated have is `name_twice`, once, by the names; a name is a document's, where it can be read, or the one stated with a digest.
///
/// Scenario: a deployment states `refunds` by two documents, `orders` by its kept digest twice, `audit` once, and a document whose name cannot be read twice.
///
/// Expected behavior:
/// - it is refused at `given` with `name_twice` of `orders` and then of `refunds`, and nothing else.
#[test]
fn two_workflows_of_one_name_are_name_twice() {
    let orders = kept(&document("orders", &json!(1)), &[]);
    let mut nameless = document("refunds", &json!(1));
    nameless["name"] = json!("Refunds");
    let mut stated = given(
        &[
            document("refunds", &json!(1)),
            document("audit", &json!(1)),
            document("refunds", &json!(2)),
            nameless.clone(),
            nameless,
        ],
        &[],
    );
    stated
        .stated
        .push(by_digest("orders", orders.digest.as_str()));
    stated
        .stated
        .push(by_digest("orders", orders.digest.as_str()));

    let refused = judged(&stated, &[orders]);

    assert_eq!(
        refused,
        at_given(vec![
            GivenReason::NameTwice {
                workflows: one("orders")
            },
            GivenReason::NameTwice {
                workflows: one("refunds")
            },
        ])
    );
}

/// A workflow stated with a digest that is not written as deployments §1 says, or that names no revision kept of that workflow, is `digest_unknown`, by the workflows' names.
///
/// Scenario: `refunds` is stated with `sha256:abc`, `orders` with a digest written rightly that nothing is kept under, and `audit` with the digest of a revision kept of `orders`.
///
/// Expected behavior:
/// - it is refused at `given` with `digest_unknown` of `audit`, `orders` and `refunds`, in that order.
#[test]
fn a_digest_that_names_no_kept_revision_of_its_workflow_is_digest_unknown() {
    let orders = kept(&document("orders", &json!(1)), &[]);
    let nothing = format!("sha256:{}", "0".repeat(64));
    let stated = Given {
        stated: vec![
            by_digest("refunds", "sha256:abc"),
            by_digest("orders", &nothing),
            by_digest("audit", orders.digest.as_str()),
        ],
        manifests: Vec::new(),
    };

    let refused = judged(&stated, &[orders]);

    assert_eq!(
        refused,
        at_given(
            ["audit", "orders", "refunds"]
                .map(|name| GivenReason::DigestUnknown {
                    workflows: one(name)
                })
                .to_vec()
        )
    );
}

/// A manifest of a kind that is kinegraph's own, of a kind that no document given names, or of a kind and version given before, is `manifest_unasked`, once for each kind and version, in the order given; it is not judged again, and of two of one kind and version the first is.
///
/// Scenario: a document names `shop.pay@1`; a revision kept of `orders`, stated by its digest, names `shop.ship@1`. The manifests given are, in order: one of `transform@1`, which has no namespace; `shop.ship@1`; `shop.pay@1` with no description, which the check refuses; `shop.pay@1` again, as the check takes it; `shop.ship@1` again; and `transform@1` again.
///
/// Expected behavior:
/// - it is refused at `given` with `manifest_unasked` of `transform@1`, then `shop.ship@1`, then `shop.pay@1`, each with no workflow;
/// - then `manifest_refused` for each finding of the first `shop.pay@1`, with its kind;
/// - the manifests of `transform@1`, unasked, give no `manifest_refused`, though the check would refuse them.
#[test]
fn an_unasked_manifest_is_manifest_unasked_once_for_its_kind_and_not_judged_again() {
    let ship = effect("shop.ship", "1", "Ship an order.");
    let orders = kept(
        &naming("orders", &json!(1), &[("shop.ship", "1")]),
        std::slice::from_ref(&ship),
    );
    let own = effect("transform", "1", "Give a value.");
    let mut stated = given(
        &[paying("refunds", &json!(1))],
        &[
            own.clone(),
            ship.clone(),
            undescribed(),
            pay("Pay an order."),
            ship,
            own,
        ],
    );
    stated
        .stated
        .push(by_digest("orders", orders.digest.as_str()));
    let unasked = |kind: &str| GivenReason::ManifestUnasked {
        workflows: Vec::new(),
        kind: KindAndVersion(kind.to_owned()),
    };
    let first = check_manifest(&parsed(&undescribed())).unwrap_err();

    let refused = judged(&stated, &[orders]);

    let mut reasons = vec![
        unasked("transform@1"),
        unasked("shop.ship@1"),
        unasked("shop.pay@1"),
    ];
    reasons.extend(
        first
            .findings
            .into_iter()
            .map(|finding| GivenReason::ManifestRefused {
                workflows: Vec::new(),
                kind: Some(KindAndVersion("shop.pay@1".to_owned())),
                finding: Finding::from(finding),
            }),
    );
    assert!(reasons.len() > 3);
    assert_eq!(refused, at_given(reasons));
}

/// Each finding of a manifest that the check refuses is `manifest_refused`, in the order in which the manifests are given and then as the check orders them, with the manifest's kind where it can be read.
///
/// Scenario: a document names `shop.pay@1` and `shop.ship@1`; the manifests given are one of `shop.ship@1` whose `kind` is a number, then one of `shop.pay@1` with no description.
///
/// Expected behavior:
/// - it is refused at `given` with `manifest_refused` for each finding of the first, with no kind, then of the second, with `shop.pay@1`.
#[test]
fn each_finding_of_a_refused_manifest_is_manifest_refused() {
    let mut kindless = effect("shop.ship", "1", "Ship an order.");
    kindless["kind"] = json!(5);
    let stated = given(
        &[naming(
            "refunds",
            &json!(1),
            &[("shop.pay", "1"), ("shop.ship", "1")],
        )],
        &[kindless.clone(), undescribed()],
    );
    let refused_as = |manifest: &Value| {
        let found = check_manifest(&parsed(manifest)).unwrap_err();
        (found.findings.into_iter())
            .map(|finding| GivenReason::ManifestRefused {
                workflows: Vec::new(),
                kind: found.kind.clone(),
                finding: Finding::from(finding),
            })
            .collect::<Vec<_>>()
    };

    let refused = judged(&stated, &[]);

    let first = refused_as(&kindless);
    assert!(matches!(
        first.as_slice(),
        [
            GivenReason::ManifestRefused {
                workflows: _,
                kind: None,
                finding: _
            },
            ..
        ]
    ));
    assert_eq!(
        refused,
        at_given([first, refused_as(&undescribed())].concat())
    );
}

/// The first stage's reasons stand in the order of deployments §8, and a stage that finds one is the last: a document that the check would refuse is not judged.
///
/// Scenario: a deployment states `refunds` twice, by documents of which one the check refuses, states `orders` with a digest kept of nothing, and gives a manifest of `shop.ship@1`, which no document names, and one of `shop.pay@1` with no description.
///
/// Expected behavior:
/// - it is refused at `given` with `name_twice`, `digest_unknown`, `manifest_unasked` and then `manifest_refused`, and nothing of `alone`.
#[test]
fn a_stage_that_finds_a_reason_is_the_last_and_its_reasons_stand_in_the_page_s_order() {
    let mut stated = given(
        &[astray("refunds"), paying("refunds", &json!(1))],
        &[undescribed(), effect("shop.ship", "1", "Ship an order.")],
    );
    stated.stated.push(by_digest("orders", "sha256:abc"));

    let refused = judged(&stated, &[]);

    let names: Vec<&str> = match &refused {
        Err(Refusal::Given { reasons }) => (reasons.iter())
            .map(|reason| match reason {
                GivenReason::NameTwice { workflows: _ } => "name_twice",
                GivenReason::DigestUnknown { workflows: _ } => "digest_unknown",
                GivenReason::ManifestUnasked {
                    workflows: _,
                    kind: _,
                } => "manifest_unasked",
                GivenReason::ManifestRefused {
                    workflows: _,
                    kind: _,
                    finding: _,
                } => "manifest_refused",
            })
            .collect(),
        Ok(()) | Err(Refusal::Alone { reasons: _ } | Refusal::Together { reasons: _ }) => {
            Vec::new()
        }
    };
    let mut expected = vec!["name_twice", "digest_unknown", "manifest_unasked"];
    expected.extend(vec!["manifest_refused"; names.len().saturating_sub(3)]);
    assert!(names.len() > 3);
    assert_eq!(names, expected);
}

/// Each finding of a document that the check refuses is `document_refused`, by the workflows' names, a document whose name cannot be read after those whose name can, each document's as the check orders them.
///
/// Scenario: a deployment states, in order, `zeta`, a document with no `name`, and `alpha`, each with an edge to a node that it does not have, and `beta`, which the check takes.
///
/// Expected behavior:
/// - it is refused at `alone` with the findings of `alpha`, then of `zeta`, each about its workflow, then of the one with no name, about none.
#[test]
fn each_finding_of_a_document_is_document_refused_by_the_workflows_names() {
    let mut nameless = astray("nameless");
    nameless.as_object_mut().unwrap().remove("name");
    let stated = given(
        &[
            astray("zeta"),
            nameless.clone(),
            astray("alpha"),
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

    assert_eq!(
        refused,
        at_alone(
            [
                refused_as(&astray("alpha"), &one("alpha")),
                refused_as(&astray("zeta"), &one("zeta")),
                refused_as(&nameless, &[]),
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
                        workflows.first().map_or("", |name| name.0.as_str()),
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
/// Scenario: a revision of `refunds` that names `shop.pay@1` is kept beside its manifest, and stated by its digest over an empty space; then the same, kept beside a manifest of `shop.pay@1` with no description.
///
/// Expected behavior:
/// - the first is made: `refunds` is added, with the kept digest;
/// - the second is refused at `alone` with `document_refused` of `refunds`, at the node's `kind`.
#[test]
fn a_revision_stated_by_its_digest_is_checked_again_beside_its_own_manifests() {
    let paid = paying("refunds", &json!(1));
    let found = kept(&paid, &[pay("Pay an order.")]);
    let mut broken = found.clone();
    broken.manifests = vec![parsed(&undescribed())];
    let stated = Given {
        stated: vec![by_digest("refunds", found.digest.as_str())],
        manifests: Vec::new(),
    };

    let made = deploy(&stated, &Live::default(), std::slice::from_ref(&found));
    let refused = judged(&stated, &[broken]);

    assert_eq!(
        made.map(|made| made
            .live()
            .revisions()
            .map(|live| live.digest().clone())
            .collect::<Vec<_>>()),
        Ok(vec![found.digest.clone()])
    );
    assert_eq!(
        refused,
        at_alone(
            (findings(&paid, &[]).into_iter())
                .map(|finding| AloneReason::DocumentRefused {
                    workflows: one("refunds"),
                    finding,
                })
                .collect()
        )
    );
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
