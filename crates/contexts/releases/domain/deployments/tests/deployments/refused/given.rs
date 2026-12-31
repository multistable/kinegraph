// SPDX-License-Identifier: Apache-2.0
//! The first stage, `given`: what a deployment is given, judged before any document is checked (deployments §3, §8).

use check::{check_manifest, parse};
use graphs::KindAndVersion;
use kinegraph_deployments::{Given, Prune};
use releases::{GivenReason, Refusal};
use serde_json::{Value, json};

use super::{at_given, by_digest, given, judged, leading_nowhere, one, parsed, undescribed};
use crate::{document, effect, kept_written, naming, pay, paying};

/// Each name that two of the workflows stated have is `name_twice`, once, by the names; a name is a document's, where it can be read, or the one stated with a digest.
///
/// Scenario: a deployment states `refunds` by two documents, `orders` by its kept digest twice, `audit` once by a document and once by its kept digest, and a document whose name cannot be read twice.
///
/// Expected behavior:
/// - it is refused at `given` with `name_twice` of `audit`, of `orders` and then of `refunds`, and nothing else.
#[test]
fn two_workflows_of_one_name_are_name_twice() {
    let orders = kept_written(&document("orders", &json!(1)), &[], Value::to_string);
    let audit = kept_written(&document("audit", &json!(2)), &[], Value::to_string);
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
    stated
        .stated
        .push(by_digest("audit", audit.digest.as_str()));

    let refused = judged(&stated, &[orders, audit]);

    assert_eq!(
        refused,
        at_given(vec![
            GivenReason::NameTwice {
                workflows: one("audit")
            },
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
    let orders = kept_written(&document("orders", &json!(1)), &[], Value::to_string);
    let nothing = format!("sha256:{}", "0".repeat(64));
    let stated = Given {
        stated: vec![
            by_digest("refunds", "sha256:abc"),
            by_digest("orders", &nothing),
            by_digest("audit", orders.digest.as_str()),
        ],
        manifests: Vec::new(),
        prune: Prune::Leave,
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

/// A manifest of a kind that is kinegraph's own, of a kind or a version that no document given names, or of a kind and version given before, is `manifest_unasked`, once for each kind and version, where the first manifest that it refuses is given; it is not judged again, and of two of one kind and version the first is.
///
/// Scenario: a document names `shop.pay@1`; a revision kept of `orders`, stated by its digest, names `shop.ship@1`. The manifests given are, in order: one of `transform@1`, which has no namespace; `shop.ship@1`; `shop.pay@1` with no description, which the check refuses; `shop.pay@2`, a version that no document names; `shop.pay@1` again, as the check takes it; `shop.ship@1` again; and `transform@1` again.
///
/// Expected behavior:
/// - it is refused at `given` with `manifest_unasked` of `transform@1`, then `shop.ship@1`, then `shop.pay@2`, then `shop.pay@1`, which stands at the second manifest of it and so after `shop.pay@2`, each with no workflow;
/// - then `manifest_refused` for each finding of the first `shop.pay@1`, with its kind;
/// - the manifests of `transform@1`, unasked, give no `manifest_refused`, though the check would refuse them.
#[test]
fn an_unasked_manifest_is_manifest_unasked_once_for_its_kind_and_not_judged_again() {
    let ship = effect("shop.ship", "1", "Ship an order.");
    let orders = kept_written(
        &naming("orders", &json!(1), &[("shop.ship", "1")]),
        std::slice::from_ref(&ship),
        Value::to_string,
    );
    let own = effect("transform", "1", "Give a value.");
    let mut stated = given(
        &[paying("refunds", &json!(1))],
        &[
            own.clone(),
            ship.clone(),
            undescribed(),
            effect("shop.pay", "2", "Pay an order."),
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
        unasked("shop.pay@2"),
        unasked("shop.pay@1"),
    ];
    reasons.extend(
        first
            .findings
            .into_iter()
            .map(|finding| GivenReason::ManifestRefused {
                workflows: Vec::new(),
                kind: Some(KindAndVersion("shop.pay@1".to_owned())),
                finding,
            }),
    );
    assert!(reasons.len() > 3);
    assert_eq!(refused, at_given(reasons));
}

/// Each finding of a manifest that the check refuses is `manifest_refused`, in the order in which the manifests are given and then as the check orders them, with the manifest's kind where it can be read.
///
/// Scenario: a document names `shop.pay@1` and `shop.ship@1`; the manifests given are one of `shop.ship@1` with no description, then one whose `kind` is a number, then one of `shop.pay@1` with no description, so that no order of their kinds is the order given.
///
/// Expected behavior:
/// - it is refused at `given` with `manifest_refused` for each finding of the first, with `shop.ship@1`, then of the second, with no kind, then of the third, with `shop.pay@1`.
#[test]
fn each_finding_of_a_refused_manifest_is_manifest_refused() {
    let mut ship = effect("shop.ship", "1", "Ship an order.");
    ship.as_object_mut().unwrap().remove("description");
    let mut kindless = effect("shop.ship", "1", "Ship an order.");
    kindless["kind"] = json!(5);
    let stated = given(
        &[naming(
            "refunds",
            &json!(1),
            &[("shop.pay", "1"), ("shop.ship", "1")],
        )],
        &[ship.clone(), kindless.clone(), undescribed()],
    );
    let refused_as = |manifest: &Value| {
        let found = check_manifest(&parsed(manifest)).unwrap_err();
        (found.findings.into_iter())
            .map(|finding| GivenReason::ManifestRefused {
                workflows: Vec::new(),
                kind: found.kind.clone(),
                finding,
            })
            .collect::<Vec<_>>()
    };

    let refused = judged(&stated, &[]);

    let second = refused_as(&kindless);
    assert!(matches!(
        second.as_slice(),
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
        at_given([refused_as(&ship), second, refused_as(&undescribed())].concat())
    );
}

/// This build reads no `node_kinds`: a manifest of a kind that a node lists only in the field that its kind's manifest marks `node_kinds` is `manifest_unasked`, until the check takes a process that takes turns and what a document names is read beside the manifests.
///
/// Scenario: a document holds a node of the process `shop.settle_return@1`, whose manifest marks `remedies` with `node_kinds`, and lists `shop.refund@1` in its `remedies`; the manifests of both kinds are given.
///
/// Expected behavior:
/// - it is refused at `given` with `manifest_unasked` of `shop.refund@1` first, with no workflow, and then whatever the check finds in the process's manifest, as `manifest_refused`.
#[test]
fn a_kind_named_only_in_a_field_marked_node_kinds_is_manifest_unasked_in_this_build() {
    let settle = json!({
        "manifest": 1,
        "kind": "shop.settle_return",
        "version": "1",
        "shape": "process",
        "description": "Settle a return by the remedy that the desk chooses, among those that the node names.",
        "config": {
            "type": "object",
            "properties": {
                "remedies": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {"kind": {"type": "string"}, "with": {"type": "object"}, "connection": {"type": "string"}},
                        "required": ["kind"]
                    }
                }
            },
            "required": ["remedies"],
            "additionalProperties": false
        },
        "node_kinds": {"stated_by": "remedies"},
        "ports": {
            "settled": {"closes": true, "schema": {"type": "object", "properties": {"remedy": {"type": "string"}}, "required": ["remedy"]}}
        },
        "messages": {
            "choose": {"type": "object", "properties": {"remedy": {"type": "string"}}, "required": ["remedy"], "additionalProperties": false}
        },
        "state": {"type": "object"}
    });
    let mut settling = document("returns", &json!(1));
    settling["nodes"].as_array_mut().unwrap().push(json!({
        "id": "settle",
        "kind": "shop.settle_return@1",
        "with": {"remedies": [{"kind": "shop.refund@1"}]}
    }));
    settling["edges"]
        .as_array_mut()
        .unwrap()
        .push(json!({"from": "make", "to": "settle"}));
    let refund = effect("shop.refund", "1", "Refund an order.");
    let stated = given(&[settling], &[settle.clone(), refund]);

    let refused = judged(&stated, &[]);

    let mut reasons = vec![GivenReason::ManifestUnasked {
        workflows: Vec::new(),
        kind: KindAndVersion("shop.refund@1".to_owned()),
    }];
    if let Err(found) = check_manifest(&parsed(&settle)) {
        reasons.extend(
            found
                .findings
                .into_iter()
                .map(|finding| GivenReason::ManifestRefused {
                    workflows: Vec::new(),
                    kind: found.kind.clone(),
                    finding,
                }),
        );
    }
    assert_eq!(refused, at_given(reasons));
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
        &[leading_nowhere("refunds"), paying("refunds", &json!(1))],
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

/// A deployment's finding of a manifest has no file, line or column, though the check read the manifest as a file's text (types §3, deployments §2).
///
/// Scenario: a document names `shop.pay@1`, and the manifest given of it has no description and is parsed as the text of the file `kinds/pay.json`.
///
/// Expected behavior:
/// - the check of that text alone gives each finding a place in the file;
/// - the deployment is refused at `given` with `manifest_refused` for each finding of the manifest, with `shop.pay@1`, each with its `at` and its message and no place in a file.
#[test]
fn a_deployment_s_finding_of_a_manifest_has_no_place_in_a_file() {
    let as_a_file = parse(&undescribed().to_string(), Some("kinds/pay.json")).unwrap();
    let mut stated = given(&[paying("refunds", &json!(1))], &[]);
    stated.manifests.push(as_a_file.clone());

    let refused = judged(&stated, &[]);

    let placed = check_manifest(&as_a_file).unwrap_err();
    assert!(
        placed
            .findings
            .iter()
            .all(|finding| finding.location.is_some())
    );
    let reasons = (check_manifest(&parsed(&undescribed()))
        .unwrap_err()
        .findings)
        .into_iter()
        .map(|finding| GivenReason::ManifestRefused {
            workflows: Vec::new(),
            kind: Some(KindAndVersion("shop.pay@1".to_owned())),
            finding,
        })
        .collect();
    assert_eq!(refused, at_given(reasons));
}
