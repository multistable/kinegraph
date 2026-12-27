// SPDX-License-Identifier: Apache-2.0
//! A revision stated by its digest, as the texts that were kept under it: what the second stage makes of them where they are not that revision's, or where the check refuses one of its manifests now; and the same texts, replaced while live.

use graphs::WorkflowName;
use kinegraph_deployments::{Given, Kept, Live, Prune, Stated, Unmade, deploy, make};
use releases::AloneReason;
use serde_json::{Value, json};

use super::{at_alone, by_digest, findings, judged, leading_nowhere, one, parsed, undescribed};
use crate::{effect, kept_written, named, naming, pay, paying, revision};

/// Returns what a deployment answers that states a document of `alpha` that the check refuses and then `refunds` by the digest of `found`, given back as `given`.
#[cfg(test)]
fn stated_as(found: &Kept, given: Kept) -> Result<(), Unmade> {
    let stated = Given {
        stated: vec![
            Stated::Document(parsed(&leading_nowhere("alpha"))),
            by_digest("refunds", found.digest.as_str()),
        ],
        manifests: Vec::new(),
        prune: Prune::Leave,
    };
    deploy(&stated, &Live::default(), &[given]).map(|_| ())
}

/// Texts given back under a revision's digest that are not that revision's make nothing, and are said apart from any refusal: another manifest, another document, or a document that does not name the workflow, by another name, whether the check takes it or refuses it, or by none.
///
/// Scenario: a revision of `refunds` that names `shop.pay@1` is kept; a deployment states a document of `alpha` that the check refuses, and then the revision by its digest, and is given back, under that digest, the texts with another manifest of `shop.pay@1`, those of another document of `refunds`, those of a document of `orders`, those of a document of `orders` that the check refuses, and those of its document with no `name`.
///
/// Expected behavior:
/// - each makes nothing, and is `KeptAstray` of `refunds` with the digest stated, and not the refusal of `alpha`.
#[test]
fn texts_that_make_another_revision_make_nothing_and_are_no_refusal() {
    let found = kept_written(
        &paying("refunds", &json!(1)),
        &[pay("Pay an order.")],
        Value::to_string,
    );
    let other_manifest = Kept {
        manifests: vec![pay("Pay an order, once.").to_string()],
        ..found.clone()
    };
    let other_document = Kept {
        document: paying("refunds", &json!(2)).to_string(),
        ..found.clone()
    };
    let other_name = Kept {
        document: paying("orders", &json!(1)).to_string(),
        ..found.clone()
    };
    let other_name_refused = Kept {
        document: leading_nowhere("orders").to_string(),
        ..found.clone()
    };
    let mut nameless = paying("refunds", &json!(1));
    nameless.as_object_mut().unwrap().remove("name");
    let no_name = Kept {
        document: nameless.to_string(),
        ..found.clone()
    };

    for given in [
        other_manifest,
        other_document,
        other_name,
        other_name_refused,
        no_name,
    ] {
        assert_eq!(
            stated_as(&found, given.clone()),
            Err(Unmade::KeptAstray {
                workflow: WorkflowName::written("refunds").unwrap(),
                revision: found.digest.clone(),
            }),
            "{given:?}"
        );
    }
}

/// A revision's own texts, given back under its digest and another workflow's name, make nothing: a digest is said of one workflow's revision.
///
/// Scenario: a revision of `orders` is kept; a deployment states a document of `alpha` that the check refuses, and then `refunds` by the digest of `orders`' revision, and is given back, under `refunds` and that digest, the texts of `orders`' revision unchanged.
///
/// Expected behavior:
/// - it makes nothing, and is `KeptAstray` of `refunds` with the digest of `orders`' revision, and not the refusal of `alpha`.
#[test]
fn a_revisions_texts_kept_under_another_workflow_make_nothing() {
    let orders = kept_written(
        &paying("orders", &json!(1)),
        &[pay("Pay an order.")],
        Value::to_string,
    );
    let under_refunds = Kept {
        workflow: WorkflowName::written("refunds").unwrap(),
        ..orders.clone()
    };

    let made = stated_as(&orders, under_refunds);

    assert_eq!(
        made,
        Err(Unmade::KeptAstray {
            workflow: WorkflowName::written("refunds").unwrap(),
            revision: orders.digest,
        })
    );
}

/// A kept manifest that parses and that the check of a manifest refuses now is left out of its revision's lock file alone: the other kinds' manifests stand, and the document is refused at the node that names its kind.
///
/// Scenario: a revision of `refunds` whose document names `shop.pay@1` and `shop.ship@1` is kept beside a manifest of `shop.pay@1` with no description and one of `shop.ship@1`, under the digest that they make; it is stated by that digest.
///
/// Expected behavior:
/// - it is refused at `alone` with `document_refused` of `refunds` for exactly the findings of its document beside the manifest of `shop.ship@1` alone: at the node of `shop.pay@1`, and at none of `shop.ship@1`.
#[test]
fn a_kept_manifest_that_the_check_refuses_now_is_left_out_alone() {
    let named = naming(
        "refunds",
        &json!(1),
        &[("shop.pay", "1"), ("shop.ship", "1")],
    );
    let ship = effect("shop.ship", "1", "Ship an order.");
    let found = kept_written(&named, &[undescribed(), ship.clone()], Value::to_string);
    let stated = Given {
        stated: vec![by_digest("refunds", found.digest.as_str())],
        manifests: Vec::new(),
        prune: Prune::Leave,
    };
    let expected: Vec<AloneReason> = (findings(&named, &[ship]).into_iter())
        .map(|finding| AloneReason::DocumentRefused {
            workflows: one("refunds"),
            finding,
        })
        .collect();

    let refused = judged(&stated, &[found]);

    assert_eq!(expected.len(), 1, "{expected:?}");
    assert_eq!(refused, at_alone(expected));
}

/// Kept texts that are not read as the revision that they were kept as are astray wherever they are read: stated by their digest, before the refusal of another workflow, and replaced while live.
///
/// Scenario: a revision of `refunds` that names `shop.pay@1` is kept under its digest as, in turn: a document that is not JSON; its document with `name` written twice, as `refunds` both times, which a reader that keeps the last of two keys reads as the revision; a manifest that is not JSON; its manifest kept twice, which makes its digest; and another manifest of `shop.pay@1`. The parse refuses the first three, the kind kept twice is the fourth's only fault, and the fifth's only fault is the digest. A deployment states a document of `alpha` that the check refuses and then the revision by the digest that it was kept under; and a revision of `refunds` that gives 2 is made over each, live.
///
/// Expected behavior:
/// - each is `KeptAstray` of `refunds` with the digest that it was kept under, stated by that digest and replaced while live;
/// - the document with `name` twice, read by a reader that keeps the last key, and the manifest kept twice, make that digest.
#[test]
fn texts_that_are_not_read_as_the_revision_are_astray_wherever_they_are_read() {
    let refunds = paying("refunds", &json!(1));
    let found = kept_written(&refunds, &[pay("Pay an order.")], Value::to_string);
    let name_twice = found.document.replacen('{', r#"{"name":"refunds","#, 1);
    let twice: Value = serde_json::from_str(&name_twice).unwrap();
    let cases = [
        Kept {
            document: "{ \"kinegraph\": 1,\n  not JSON".to_owned(),
            ..found.clone()
        },
        Kept {
            document: name_twice,
            ..found.clone()
        },
        Kept {
            manifests: vec!["{ \"manifest\": 1,\n  not JSON".to_owned()],
            ..found.clone()
        },
        Kept {
            manifests: vec![found.manifests[0].clone(), found.manifests[0].clone()],
            ..found.clone()
        },
        Kept {
            manifests: vec![pay("Pay an order, once.").to_string()],
            ..found.clone()
        },
    ];
    let replacing = revision(&paying("refunds", &json!(2)), &[pay("Pay an order.")]);

    assert_eq!(twice, refunds);
    assert_eq!(
        named(&refunds, &[pay("Pay an order."), pay("Pay an order.")]),
        found.digest
    );
    for given in cases {
        let expected = Err(Unmade::KeptAstray {
            workflow: WorkflowName::written("refunds").unwrap(),
            revision: given.digest.clone(),
        });
        assert_eq!(stated_as(&given, given.clone()), expected, "{given:?}");
        assert_eq!(
            make(&Live::read([&given]), [replacing.clone()], Prune::Leave).map(|_| ()),
            expected,
            "{given:?}"
        );
    }
}

/// Kept texts that the check takes, beside a manifest that their document does not ask for, make another digest than the one that they were kept under: stated by that digest, they are astray, found by the comparison after the check; replaced while live, they are read as kept.
///
/// Scenario: a revision of `refunds` that names `shop.pay@1` is kept with its manifest and one of `shop.ship@1`, which its document does not name, under the digest that the three texts make. A deployment states it by that digest alone; and a revision of `refunds` that gives 2 is made over it, live.
///
/// Expected behavior:
/// - the texts are read as the revision kept, and the check takes its document beside the two manifests;
/// - stated by its digest, it is `KeptAstray` of `refunds` with that digest, since the revision checked names only the manifest of `shop.pay@1`;
/// - replaced while live, a deployment is made.
#[test]
fn kept_texts_that_pass_the_check_and_make_another_digest_are_astray() {
    let refunds = paying("refunds", &json!(1));
    let given = kept_written(
        &refunds,
        &[
            pay("Pay an order."),
            effect("shop.ship", "1", "Ship an order."),
        ],
        Value::to_string,
    );
    let stated = Given {
        stated: vec![by_digest("refunds", given.digest.as_str())],
        manifests: Vec::new(),
        prune: Prune::Leave,
    };
    let replacing = revision(&paying("refunds", &json!(2)), &[pay("Pay an order.")]);

    assert!(given.revision().is_some());
    assert_eq!(
        deploy(&stated, &Live::default(), std::slice::from_ref(&given)).map(|_| ()),
        Err(Unmade::KeptAstray {
            workflow: WorkflowName::written("refunds").unwrap(),
            revision: given.digest.clone(),
        })
    );
    assert!(make(&Live::read([&given]), [replacing], Prune::Leave).is_ok());
}

/// A revision kept with no manifest of a kind that its document names, under the digest that its texts make, is that revision as it was kept: stated by its digest, its document is refused at the node of that kind, by the check's own finding.
///
/// Scenario: a revision of `refunds` that names `shop.pay@1` is kept with no manifest, under the digest that its document alone makes; it is stated by that digest.
///
/// Expected behavior:
/// - it is refused at `alone` with `document_refused` of `refunds` for exactly the findings of its document beside no manifest, at the node of `shop.pay@1`.
#[test]
fn a_revision_kept_with_no_manifest_of_a_kind_that_it_names_is_refused_at_its_node() {
    let refunds = paying("refunds", &json!(1));
    let found = kept_written(&refunds, &[], Value::to_string);
    let stated = Given {
        stated: vec![by_digest("refunds", found.digest.as_str())],
        manifests: Vec::new(),
        prune: Prune::Leave,
    };
    let expected: Vec<AloneReason> = (findings(&refunds, &[]).into_iter())
        .map(|finding| AloneReason::DocumentRefused {
            workflows: one("refunds"),
            finding,
        })
        .collect();

    let refused = judged(&stated, &[found]);

    assert_eq!(expected.len(), 1, "{expected:?}");
    assert_eq!(refused, at_alone(expected));
}
