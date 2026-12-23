// SPDX-License-Identifier: Apache-2.0
//! A revision stated by its digest, as the texts that were kept under it: what the second stage makes of them where they are not that revision's, or where one of its manifests is no longer read.

use graphs::WorkflowName;
use kinegraph_deployments::{Given, Kept, Live, Stated, Unmade, deploy};
use releases::AloneReason;
use serde_json::json;

use super::{astray, at_alone, by_digest, findings, judged, kept, one, parsed};
use crate::{effect, naming, pay, paying};

/// Returns what a deployment answers that states a document of `alpha` that the check refuses and then `refunds` by the digest of `found`, given back as `given`.
#[cfg(test)]
fn stated_as(found: &Kept, given: Kept) -> Result<(), Unmade> {
    let stated = Given {
        stated: vec![
            Stated::Document(parsed(&astray("alpha"))),
            by_digest("refunds", found.digest.as_str()),
        ],
        manifests: Vec::new(),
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
    let found = kept(&paying("refunds", &json!(1)), &[pay("Pay an order.")]);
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
        document: astray("orders").to_string(),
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
    let orders = kept(&paying("orders", &json!(1)), &[pay("Pay an order.")]);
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

/// A kept manifest that the parse refuses is left out of its revision's lock file alone: the other kinds' manifests stand.
///
/// Scenario: a revision of `refunds` whose document names `shop.pay@1` and `shop.ship@1` is kept beside a manifest of each; the text of the first is then no JSON; it is stated by its digest.
///
/// Expected behavior:
/// - it is refused at `alone` with `document_refused` of `refunds` for exactly the findings of its document beside the manifest of `shop.ship@1` alone: at the node of `shop.pay@1`, and at none of `shop.ship@1`.
#[test]
fn a_kept_manifest_that_the_parse_refuses_is_left_out_alone() {
    let named = naming(
        "refunds",
        &json!(1),
        &[("shop.pay", "1"), ("shop.ship", "1")],
    );
    let ship = effect("shop.ship", "1", "Ship an order.");
    let mut found = kept(&named, &[pay("Pay an order."), ship.clone()]);
    found.manifests[0] = "{\"manifest\": 1,".to_owned();
    let stated = Given {
        stated: vec![by_digest("refunds", found.digest.as_str())],
        manifests: Vec::new(),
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
