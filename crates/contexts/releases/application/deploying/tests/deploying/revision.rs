// SPDX-License-Identifier: Apache-2.0
//! `revision` answers one revision of a workflow, by its digest, as it was kept: its document and its manifests, each a JSON object (deployments §1, API §7.2).

use at_once::at_once;
use kinegraph_deploying::{NotAnswered, revision};
use releases::{RevisionBody, RevisionReply};
use serde_json::{Map, Value, json};

use access::Space;

use crate::keeping::{Fault, Keeping};
use crate::{deploy, document, kept, shop};

/// Returns the JSON object `value`.
fn object(value: Value) -> Map<String, Value> {
    serde_json::from_value(value).unwrap()
}

/// Returns the manifest of the effect `shop.pay@1`.
fn pay() -> Value {
    effect("shop.pay", "1")
}

/// Returns the manifest of the effect `kind` at `version`.
fn effect(kind: &str, version: &str) -> Value {
    json!({
        "manifest": 1,
        "kind": kind,
        "version": version,
        "shape": "effect",
        "description": "Pay an order.",
        "config": {"type": "object", "additionalProperties": false},
        "ports": {"main": {"schema": {"type": "object"}}}
    })
}

/// A revision is answered as it was kept: its document, and its manifests in the order kept, each read from its text as it was written, across lines and with characters past ASCII.
///
/// Scenario: a revision of `refunds` that names `shop.pay@1` and `shop.mail@2` is kept in `shop` under its digest, with its document written across lines that end in a carriage return and a line feed, and the two kinds' manifests, each written across lines; `revision` is asked for it by its workflow and its digest.
///
/// Expected behavior:
/// - it answers the document and the two manifests, in the order kept, each as the object that its text holds.
#[test]
fn a_revision_is_answered_with_its_document_and_its_manifests_as_kept() {
    let adapter = Keeping::default();
    let refunds = json!({
        "kinegraph": 1,
        "name": "refunds",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "make", "kind": "transform@1", "with": {"value": "é 𝄞"}},
            {"id": "pay", "kind": "shop.pay@1"},
            {"id": "mail", "kind": "shop.mail@2"}
        ],
        "edges": [
            {"from": "start", "to": "make"},
            {"from": "make", "to": "pay"},
            {"from": "pay", "to": "mail"}
        ]
    });
    let other = effect("shop.mail", "2");
    let text = format!("{refunds:#}").replace('\n', "\r\n");
    let manifests = [format!("{:#}\n", pay()), format!("{other:#}\n")];
    let kept = kept("refunds", &text, &[&manifests[0], &manifests[1]]);
    deploy(&adapter, &shop(), std::slice::from_ref(&kept));
    let body = RevisionBody {
        workflow: kept.workflow.clone(),
        revision: kept.digest.clone(),
    };

    let answered = at_once(revision(&adapter, &shop(), &body)).unwrap();

    assert_eq!(
        answered,
        Ok(RevisionReply {
            document: object(refunds),
            manifests: vec![object(pay()), object(other)],
        })
    );
}

/// A revision is answered as it was kept beside a manifest that its document does not ask for: what a revision is, is its texts under the digest that they make, and not what this build's check asks for.
///
/// Scenario: a revision of `refunds` that names `shop.pay@1` is kept in `shop` with that kind's manifest and then one of `shop.ship@1`, which its document does not name, under the digest that the three texts make; `revision` is asked for it by its workflow and its digest.
///
/// Expected behavior:
/// - it answers the document and both manifests, in the order kept.
#[test]
fn a_revision_kept_with_a_manifest_that_its_document_does_not_ask_for_is_answered_as_kept() {
    let adapter = Keeping::default();
    let refunds = json!({
        "kinegraph": 1,
        "name": "refunds",
        "nodes": [{"id": "start", "kind": "on_start@1"}, {"id": "pay", "kind": "shop.pay@1"}],
        "edges": [{"from": "start", "to": "pay"}]
    });
    let ship = effect("shop.ship", "1");
    let kept = kept(
        "refunds",
        &refunds.to_string(),
        &[&pay().to_string(), &ship.to_string()],
    );
    deploy(&adapter, &shop(), std::slice::from_ref(&kept));
    let body = RevisionBody {
        workflow: kept.workflow.clone(),
        revision: kept.digest.clone(),
    };

    assert_eq!(
        at_once(revision(&adapter, &shop(), &body)).unwrap(),
        Ok(RevisionReply {
            document: object(refunds),
            manifests: vec![object(pay()), object(ship)],
        })
    );
}

/// A revision kept is answered after another revision of its workflow has taken its place, since a revision kept is never dropped.
///
/// Scenario: a revision of `refunds` that gives 1 is deployed in `shop`, then one that gives 2; `revision` is asked for the first.
///
/// Expected behavior:
/// - it answers the first revision's document, with no manifest.
#[test]
fn a_revision_no_longer_live_is_answered_as_it_was_kept() {
    let adapter = Keeping::default();
    let first = document("refunds", &json!(1));
    let kept_first = kept("refunds", &first.to_string(), &[]);
    let later = kept("refunds", &document("refunds", &json!(2)).to_string(), &[]);
    deploy(&adapter, &shop(), std::slice::from_ref(&kept_first));
    deploy(&adapter, &shop(), &[later]);
    let body = RevisionBody {
        workflow: kept_first.workflow.clone(),
        revision: kept_first.digest.clone(),
    };

    assert_eq!(
        at_once(revision(&adapter, &shop(), &body)).unwrap(),
        Ok(RevisionReply {
            document: object(first),
            manifests: Vec::new(),
        })
    );
}

/// A revision that is not kept for the workflow asked, under the digest asked, is not found.
///
/// Scenario: a revision of `orders` and one of `refunds` are kept in `shop`; `revision` is asked for `refunds` under a digest that names nothing kept, for `refunds` under the digest of `orders`' revision, and for `orders` in another space.
///
/// Expected behavior:
/// - each is `NotFound`.
#[test]
fn a_revision_not_kept_for_its_workflow_under_its_digest_is_not_found() {
    let adapter = Keeping::default();
    let orders = kept("orders", &document("orders", &json!(1)).to_string(), &[]);
    let refunds = kept("refunds", &document("refunds", &json!(1)).to_string(), &[]);
    deploy(&adapter, &shop(), &[orders.clone(), refunds.clone()]);
    let shop = shop();
    let other = "north".parse().unwrap();
    let ask = |space: &Space, workflow: &deployments::Kept, digest: &deployments::Kept| {
        let body = RevisionBody {
            workflow: workflow.workflow.clone(),
            revision: digest.digest.clone(),
        };
        at_once(revision(&adapter, space, &body)).unwrap()
    };
    let nothing = kept("refunds", "{}", &[]);

    assert_eq!(ask(&shop, &refunds, &nothing), Err(NotAnswered::NotFound));
    assert_eq!(ask(&shop, &refunds, &orders), Err(NotAnswered::NotFound));
    assert_eq!(ask(&other, &orders, &orders), Err(NotAnswered::NotFound));
}

/// Kept texts that are not read as the revision that they were kept as are a fault of the server's own, as they are wherever they are read: a document that names no workflow, texts that the parse refuses, a kind and version kept twice, and texts that make another digest.
///
/// Scenario: revisions of `refunds` that name `shop.pay@1` are kept in `shop`, each in an adapter of its own: a document that is a list, under the digest that it makes; one that is no JSON; its document with `name` written twice, as `refunds` both times, under the digest that a reader keeping the last of two keys makes of it; its manifest no JSON, which is kept, as the document that is no JSON is, under the digest of the document's text; its manifest kept twice, under the digest that it makes; and its document and manifest under the digest of another manifest of `shop.pay@1`. The list fails the hold on the name alone, the manifest kept twice the kind kept twice alone, and the last the digest alone; the parse refuses the other three, and the manifest that is no JSON fails the digest too. `revision` is asked for each.
///
/// Expected behavior:
/// - each is `Unreadable`.
#[test]
fn kept_texts_not_read_as_the_revision_are_unreadable() {
    let refunds = json!({
        "kinegraph": 1,
        "name": "refunds",
        "nodes": [{"id": "start", "kind": "on_start@1"}, {"id": "pay", "kind": "shop.pay@1"}],
        "edges": [{"from": "start", "to": "pay"}]
    })
    .to_string();
    let manifest = pay().to_string();
    let name_twice = refunds.replacen('{', r#"{"name": "refunds", "#, 1);
    let mut other = pay();
    other["description"] = json!("Pay an order, once.");
    let revisions = [
        kept("refunds", "[1]", &[]),
        kept("refunds", "{ \"kinegraph\": 1,\n  not JSON", &[&manifest]),
        kept("refunds", &name_twice, &[&manifest]),
        kept("refunds", &refunds, &["{ \"manifest\": 1,\n  not JSON"]),
        kept("refunds", &refunds, &[&manifest, &manifest]),
        deployments::Kept {
            digest: kept("refunds", &refunds, &[&other.to_string()]).digest,
            ..kept("refunds", &refunds, &[&manifest])
        },
    ];

    assert_eq!(
        revisions[2].digest,
        kept("refunds", &refunds, &[&manifest]).digest
    );
    assert_eq!(
        revisions[4].digest,
        kept("refunds", &refunds, &[&manifest]).digest
    );
    for kept in &revisions {
        let adapter = Keeping::default();
        deploy(&adapter, &shop(), std::slice::from_ref(kept));
        let body = RevisionBody {
            workflow: kept.workflow.clone(),
            revision: kept.digest.clone(),
        };

        assert_eq!(
            at_once(revision(&adapter, &shop(), &body)).unwrap(),
            Err(NotAnswered::Unreadable),
            "{kept:?}"
        );
    }
}

/// Texts given back under a revision's digest that are not that revision's are a fault of the server's own: a revision is read back and held to its workflow and its digest, as a live one that a deployment replaces is.
///
/// Scenario: in one space, the texts of a revision of `orders` are kept as `refunds`' under the digest that they make; in another, the texts of a revision of `refunds` that gives 1 are kept under the digest of the one that gives 2. `revision` is asked for each as it was kept.
///
/// Expected behavior:
/// - each is `Unreadable`.
#[test]
fn texts_that_are_not_the_revision_kept_are_unreadable() {
    let orders = kept("orders", &document("orders", &json!(1)).to_string(), &[]);
    let refunds = kept("refunds", &document("refunds", &json!(1)).to_string(), &[]);
    let later = kept("refunds", &document("refunds", &json!(2)).to_string(), &[]);
    let astray = [
        deployments::Kept {
            workflow: refunds.workflow.clone(),
            ..orders
        },
        deployments::Kept {
            digest: later.digest,
            ..refunds
        },
    ];

    for kept in &astray {
        let adapter = Keeping::default();
        deploy(&adapter, &shop(), std::slice::from_ref(kept));
        let body = RevisionBody {
            workflow: kept.workflow.clone(),
            revision: kept.digest.clone(),
        };

        assert_eq!(
            at_once(revision(&adapter, &shop(), &body)).unwrap(),
            Err(NotAnswered::Unreadable),
            "{kept:?}"
        );
    }
}

/// What keeps the deployments that does not serve the call, or cannot read what it holds, is said so.
///
/// Scenario: `revision` is asked of an adapter that answers that it is unavailable, and of one that answers that what it keeps cannot be read.
///
/// Expected behavior:
/// - the first is `Unavailable`, the second `Unreadable`.
#[test]
fn a_store_that_does_not_serve_the_call_or_cannot_read_is_said_so() {
    let kept = kept("refunds", "{}", &[]);
    let body = RevisionBody {
        workflow: kept.workflow,
        revision: kept.digest,
    };
    let ask = |fault: Fault| at_once(revision(&Keeping::with(fault), &shop(), &body)).unwrap();

    assert_eq!(ask(Fault::Unavailable), Err(NotAnswered::Unavailable));
    assert_eq!(ask(Fault::Unreadable), Err(NotAnswered::Unreadable));
}
