// SPDX-License-Identifier: Apache-2.0
//! What is live, read from the texts that were kept: each revision for what a deployment needs of it, none checked again, and a text that cannot be read so the store's fault (deployments §3, §6).

use check::LockFile;
use graphs::{Digest, KindAndVersion, Name, WorkflowName};
use kinegraph_deployments::{Kept, Live, Revision, Unmade, make};
use releases::{Change, Differs};
use serde_json::{Value, json};

use crate::{document, pay, paying, revision};

/// Returns the revision `revision` of the workflow `workflow` as it is kept: `document` and each of `manifests` written across lines.
fn kept(workflow: &str, revision: &Digest, document: &Value, manifests: &[Value]) -> Kept {
    Kept {
        workflow: WorkflowName::written(workflow).unwrap(),
        digest: revision.clone(),
        document: format!("{document:#}\n"),
        manifests: (manifests.iter())
            .map(|manifest| format!("{manifest:#}\n"))
            .collect(),
    }
}

/// Returns `revision` as it is kept, its document `document` and its manifests `manifests`.
fn kept_as(revision: &Revision, document: &Value, manifests: &[Value]) -> Kept {
    kept(
        revision.workflow().as_str(),
        revision.digest(),
        document,
        manifests,
    )
}

/// A revision read from the texts that it was kept as is live as the revision that was kept is.
///
/// Scenario: a revision of `orders` that names no kind, and one of `refunds` that names `shop.pay@1` beside its manifest, are kept as texts written across lines, and what is live is read from those texts.
///
/// Expected behavior:
/// - what is live is what is live where the two revisions are, as the check made them.
#[test]
fn a_revision_read_from_its_texts_is_live_as_the_revision_that_was_kept() {
    let orders = document("orders", &json!(1));
    let refunds = paying("refunds", &json!(2));
    let manifest = pay("Pay an order.");
    let kept_orders = revision(&orders, &[]);
    let kept_refunds = revision(&refunds, std::slice::from_ref(&manifest));

    let live = Live::read([
        &kept_as(&kept_orders, &orders, &[]),
        &kept_as(&kept_refunds, &refunds, std::slice::from_ref(&manifest)),
    ]);

    assert_eq!(live, Ok(Live::new([kept_orders, kept_refunds])));
}

/// A live revision is read and not checked again, and keeps the digest that it was kept under; what differs between it and a revision made live in its place is read from its texts.
///
/// Scenario: a revision of `refunds` is kept under a digest of zeros, with a document whose one node `pay` names `shop.pay@1` and whose edge leaves for a node that is not there, and a manifest of `shop.pay@1` that states no configuration and no ports: the check refuses both. What is live is read from those texts, and a revision of `refunds` that pays after a start and a transform, beside another manifest of `shop.pay@1`, is made live over it.
///
/// Expected behavior:
/// - the check refuses the document and the manifest, and what is live is read all the same, `refunds` under the digest of zeros;
/// - the one change is `refunds` changed: its nodes `make` and `start`, its field `edges` and its kind `shop.pay@1` differ.
#[test]
fn a_live_revision_is_read_and_not_checked_again() {
    let zeros: Digest = format!("sha256:{}", "0".repeat(64)).parse().unwrap();
    let document = json!({
        "kinegraph": 1,
        "name": "refunds",
        "nodes": [{"id": "pay", "kind": "shop.pay@1"}],
        "edges": [{"from": "pay", "to": "gone"}]
    });
    let manifest = json!({"manifest": 1, "kind": "shop.pay", "version": "1", "shape": "effect"});
    let parsed = check::parse(&document.to_string(), None).unwrap();
    let parsed_manifest = check::parse(&manifest.to_string(), None).unwrap();
    let stated = revision(&paying("refunds", &json!(2)), &[pay("Pay an order.")]);

    let live = Live::read([&kept("refunds", &zeros, &document, &[manifest])]).unwrap();
    let made = make(&live, [stated.clone()]);

    assert!(check::check(&parsed, &LockFile::empty()).is_err());
    assert!(check::check_manifest(&parsed_manifest).is_err());
    assert_eq!(
        (live.revisions())
            .map(|revision| (revision.workflow().as_str(), revision.digest()))
            .collect::<Vec<_>>(),
        [("refunds", &zeros)]
    );
    assert_eq!(
        made.changes(),
        [Change::Changed {
            workflow: WorkflowName::written("refunds").unwrap(),
            revision: stated.digest().clone(),
            differs: Differs {
                nodes: vec![Name("make".to_owned()), Name("start".to_owned())],
                fields: vec!["edges".to_owned()],
                kinds: vec![KindAndVersion("shop.pay@1".to_owned())],
            },
        }]
    );
}

/// A kept text that cannot be read for what a deployment needs of a live revision is the store's fault, and nothing of it is left out.
///
/// Scenario: what is live is read from a revision of `orders` and a revision of `refunds` kept with one text that cannot be read so, in turn: a document that is not JSON, one that is a list, one that names `orders`, one that names no workflow; a manifest that is not JSON, one that states no kind, one whose kind is not of its form, one that states no version, one whose version is a number, and a manifest given twice.
///
/// Expected behavior:
/// - each is `KeptAstray` of `refunds`, with the digest that it was kept under.
#[test]
fn a_live_text_that_cannot_be_read_is_kept_astray() {
    let digest = revision(&paying("refunds", &json!(2)), &[pay("Pay an order.")])
        .digest()
        .clone();
    let refunds = paying("refunds", &json!(2));
    let manifest = pay("Pay an order.");
    let with = |key: &str, value: Value| {
        let mut changed = manifest.clone();
        changed[key] = value;
        changed
    };
    let without = |key: &str| {
        let mut changed = manifest.clone();
        changed.as_object_mut().unwrap().remove(key);
        changed
    };
    let orders = kept_as(
        &revision(&document("orders", &json!(1)), &[]),
        &document("orders", &json!(1)),
        &[],
    );
    let good = kept(
        "refunds",
        &digest,
        &refunds,
        std::slice::from_ref(&manifest),
    );
    let document_as = |text: &str| Kept {
        document: text.to_owned(),
        ..good.clone()
    };
    let manifests_as = |manifests: &[Value]| kept("refunds", &digest, &refunds, manifests);
    let unreadable = [
        document_as("{ \"kinegraph\": 1,\n  not JSON"),
        document_as("[1]"),
        document_as(&document("orders", &json!(2)).to_string()),
        document_as(&json!({"kinegraph": 1, "nodes": []}).to_string()),
        Kept {
            manifests: vec!["{ \"manifest\": 1,\n  not JSON".to_owned()],
            ..good.clone()
        },
        manifests_as(&[without("kind")]),
        manifests_as(&[with("kind", json!("Shop.Pay"))]),
        manifests_as(&[without("version")]),
        manifests_as(&[with("version", json!(1))]),
        manifests_as(&[manifest.clone(), manifest.clone()]),
    ];

    assert!(Live::read([&orders, &good]).is_ok());
    for kept in &unreadable {
        assert_eq!(
            Live::read([&orders, kept]),
            Err(Unmade::KeptAstray {
                workflow: WorkflowName::written("refunds").unwrap(),
                revision: digest.clone(),
            }),
            "{kept:?}"
        );
    }
}
