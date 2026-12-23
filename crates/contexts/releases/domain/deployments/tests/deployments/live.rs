// SPDX-License-Identifier: Apache-2.0
//! What is live, given as the texts that were kept: each revision by its workflow and its digest, its texts read only where a revision stated replaces it, held then to its digest and checked by nothing, and texts that are not its digest's the store's fault (deployments §1, §6).

use check::LockFile;
use graphs::{Digest, KindAndVersion, Name, WorkflowName};
use kinegraph_deployments::{Kept, Live, Revision, Unmade, make};
use releases::{Change, Differs};
use serde_json::{Value, json};

use crate::{document, effect, pay, paying, revision};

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

/// Returns the changes that `make` makes of `stated` over `live`.
fn changes(live: &Live, stated: &Revision) -> Result<Vec<Change>, Unmade> {
    make(live, [stated.clone()]).map(|made| made.changes().to_vec())
}

/// A revision given as the texts that it was kept as is live as the revision that was kept is, and what differs where another replaces it is read from those texts as it is from the revision.
///
/// Scenario: a revision of `orders` that names no kind, and one of `refunds` that names `shop.pay@1` beside its manifest, are kept as texts written across lines; what is live is given as those texts, and as the two revisions, and over each a revision of `refunds` that gives another value beside another manifest of `shop.pay@1` is made live.
///
/// Expected behavior:
/// - what is live is the same, given either way;
/// - the changes made over each are the same: `refunds` changed, its node `make` and its kind `shop.pay@1` differing.
#[test]
fn a_revision_read_from_its_texts_is_live_as_the_revision_that_was_kept() {
    let orders = document("orders", &json!(1));
    let refunds = paying("refunds", &json!(2));
    let manifest = pay("Pay an order.");
    let kept_orders = revision(&orders, &[]);
    let kept_refunds = revision(&refunds, std::slice::from_ref(&manifest));
    let stated = revision(&paying("refunds", &json!(3)), &[pay("Pay an order, once.")]);

    let read = Live::read([
        &kept_as(&kept_orders, &orders, &[]),
        &kept_as(&kept_refunds, &refunds, std::slice::from_ref(&manifest)),
    ]);
    let made = Live::new([kept_orders, kept_refunds]);

    assert_eq!(read, made);
    assert_eq!(changes(&read, &stated), changes(&made, &stated));
    assert_eq!(
        changes(&read, &stated),
        Ok(vec![Change::Changed {
            workflow: WorkflowName::written("refunds").unwrap(),
            revision: stated.digest().clone(),
            differs: Differs {
                nodes: vec![Name("make".to_owned())],
                fields: Vec::new(),
                kinds: vec![KindAndVersion("shop.pay@1".to_owned())],
            },
        }])
    );
}

/// A live revision that a revision stated replaces is read and not checked again, and is held to the digest that its texts make, worked out as a revision's is; what differs between the two is read from its texts.
///
/// Scenario: a revision of `refunds` is kept, with a document whose one node `pay` names `shop.pay@1` and whose edge leaves for a node that is not there, and a manifest of `shop.pay@1` that states no configuration and no ports: the check refuses both. It is kept under the digest of deployments §1 that the two make, worked out here apart from the crate. A revision of `refunds` that pays after a start and a transform, beside another manifest of `shop.pay@1`, is made live over it.
///
/// Expected behavior:
/// - the check refuses the document and the manifest, and what is live is `refunds` under that digest;
/// - the one change is `refunds` changed: its nodes `make` and `start`, its field `edges` and its kind `shop.pay@1` differ.
#[test]
fn a_live_revision_is_read_and_not_checked_again() {
    let document = json!({
        "kinegraph": 1,
        "name": "refunds",
        "nodes": [{"id": "pay", "kind": "shop.pay@1"}],
        "edges": [{"from": "pay", "to": "gone"}]
    });
    let manifest = json!({"manifest": 1, "kind": "shop.pay", "version": "1", "shape": "effect"});
    let named = check::digest(&json!({
        "document": check::digest(&document).as_str(),
        "kinds": {"shop.pay@1": check::digest(&manifest).as_str()}
    }));
    let parsed = check::parse(&document.to_string(), None).unwrap();
    let parsed_manifest = check::parse(&manifest.to_string(), None).unwrap();
    let stated = revision(&paying("refunds", &json!(2)), &[pay("Pay an order.")]);

    let live = Live::read([&kept("refunds", &named, &document, &[manifest])]);

    assert!(check::check(&parsed, &LockFile::empty()).is_err());
    assert!(check::check_manifest(&parsed_manifest).is_err());
    assert_eq!(
        (live.revisions())
            .map(|(workflow, digest)| (workflow.as_str(), digest))
            .collect::<Vec<_>>(),
        [("refunds", &named)]
    );
    assert_eq!(
        changes(&live, &stated),
        Ok(vec![Change::Changed {
            workflow: WorkflowName::written("refunds").unwrap(),
            revision: stated.digest().clone(),
            differs: Differs {
                nodes: vec![Name("make".to_owned()), Name("start".to_owned())],
                fields: vec!["edges".to_owned()],
                kinds: vec![KindAndVersion("shop.pay@1".to_owned())],
            },
        }])
    );
}

/// A live revision whose texts cannot be read stops no deployment that does not replace it: its texts are read only where a revision stated takes its place.
///
/// Scenario: what is live is given as a revision of `orders` and one of `refunds`, kept under the digest of a revision of `refunds` that pays, with a document whose text starts with U+FEFF, which the parse refuses, and a manifest that is not JSON. Over it, a revision of `orders` that gives another value is made live; and then the revision of `refunds` whose digest the live one was kept under.
///
/// Expected behavior:
/// - the first makes one change, `orders` changed, and `refunds` stays live under its digest;
/// - the second makes no change.
#[test]
fn a_live_text_is_read_only_where_it_is_replaced() {
    let refunds = revision(&paying("refunds", &json!(2)), &[pay("Pay an order.")]);
    let orders = revision(&document("orders", &json!(1)), &[]);
    let unreadable = Kept {
        workflow: refunds.workflow().clone(),
        digest: refunds.digest().clone(),
        document: format!("\u{feff}{}", paying("refunds", &json!(2))),
        manifests: vec!["{ \"manifest\": 1,\n  not JSON".to_owned()],
    };
    let live = Live::read([
        &kept_as(&orders, &document("orders", &json!(1)), &[]),
        &unreadable,
    ]);
    let changed = revision(&document("orders", &json!(2)), &[]);

    let made = make(&live, [changed.clone()]).unwrap();

    assert_eq!(
        made.changes(),
        [Change::Changed {
            workflow: WorkflowName::written("orders").unwrap(),
            revision: changed.digest().clone(),
            differs: Differs {
                nodes: vec![Name("make".to_owned())],
                fields: Vec::new(),
                kinds: Vec::new(),
            },
        }]
    );
    assert_eq!(
        made.live().digest(refunds.workflow()),
        Some(refunds.digest())
    );
    assert_eq!(changes(&live, &refunds), Ok(Vec::new()));
}

/// Texts of a live revision that a revision stated replaces, that cannot be read for what differs or that make another digest than the one that it was kept under, are not what was kept: the store's fault, with nothing of them left out.
///
/// Scenario: what is live is given as a revision of `orders` and a revision of `refunds` kept under the digest of a revision that pays, with one text that is not that revision's, in turn: a document that is not JSON, one that is a list, one that names `orders`, one that names no workflow; a manifest that is not JSON, one that states no kind, one whose kind is not of its form, one that states no version, one whose version is a number, and a manifest given twice; no manifest, a manifest of another kind beside its own, and another manifest of its own kind. Then `refunds` is kept as the texts of `orders`' revision under that revision's digest, which they make. Over each, a revision of `refunds` that gives another value is made live; and over the revision's own texts.
///
/// Expected behavior:
/// - over the revision's own texts, it is made;
/// - over each other, it is `KeptAstray` of `refunds`, with the digest that it was kept under;
/// - over the texts of `orders` kept as `refunds`', it is `KeptAstray` of `refunds` with the digest of `orders`' revision, since its document names `orders`, though its texts make that digest.
#[test]
fn replaced_live_texts_not_of_their_digest_are_kept_astray() {
    let refunds = paying("refunds", &json!(2));
    let manifest = pay("Pay an order.");
    let digest = revision(&refunds, std::slice::from_ref(&manifest))
        .digest()
        .clone();
    let stated = revision(
        &paying("refunds", &json!(3)),
        std::slice::from_ref(&manifest),
    );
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
    let astray = [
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
        manifests_as(&[]),
        manifests_as(&[manifest.clone(), effect("shop.mail", "1", "Mail an order.")]),
        manifests_as(&[pay("Pay an order, once.")]),
    ];

    assert!(make(&Live::read([&orders, &good]), [stated.clone()]).is_ok());
    for kept in &astray {
        assert_eq!(
            make(&Live::read([&orders, kept]), [stated.clone()]),
            Err(Unmade::KeptAstray {
                workflow: WorkflowName::written("refunds").unwrap(),
                revision: digest.clone(),
            }),
            "{kept:?}"
        );
    }
    let elsewhere = Kept {
        workflow: WorkflowName::written("refunds").unwrap(),
        ..orders.clone()
    };
    assert_eq!(
        make(&Live::read([&elsewhere]), [stated]),
        Err(Unmade::KeptAstray {
            workflow: WorkflowName::written("refunds").unwrap(),
            revision: orders.digest,
        })
    );
}
