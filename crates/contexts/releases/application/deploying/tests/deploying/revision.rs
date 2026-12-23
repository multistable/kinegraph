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
    json!({
        "manifest": 1,
        "kind": "shop.pay",
        "version": "1",
        "shape": "effect",
        "description": "Pay an order.",
        "config": {"type": "object", "additionalProperties": false},
        "ports": {"main": {"schema": {"type": "object"}}}
    })
}

/// A revision is answered as it was kept: its document, and its manifests in the order kept, each read from its text as it was written, across lines and with characters past ASCII.
///
/// Scenario: a revision of `refunds` is kept in `shop` with its document written across lines that end in a carriage return and a line feed, and two manifests, each written across lines; `revision` is asked for it by its workflow and its digest.
///
/// Expected behavior:
/// - it answers the document and the two manifests, in the order kept, each as the object that its text holds.
#[test]
fn a_revision_is_answered_with_its_document_and_its_manifests_as_kept() {
    let adapter = Keeping::default();
    let refunds = document("refunds", &json!("é 𝄞"));
    let other = json!({"manifest": 1, "kind": "shop.mail", "version": "2"});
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

/// A text kept that is no JSON object is a fault of the server's own, since what keeps the revisions judges nothing.
///
/// Scenario: revisions of `refunds` are kept in `shop` whose document is a list, whose document is no JSON, whose document names a key twice, and whose one manifest is no JSON; `revision` is asked for each.
///
/// Expected behavior:
/// - each is `Unreadable`.
#[test]
fn a_kept_text_that_is_no_json_object_is_unreadable() {
    let good = document("refunds", &json!(1)).to_string();
    let revisions = [
        kept("refunds", "[1]", &[]),
        kept("refunds", "{ \"kinegraph\": 1,\n  not JSON", &[]),
        kept(
            "refunds",
            "{\"name\": \"refunds\", \"name\": \"orders\"}",
            &[],
        ),
        kept("refunds", &good, &["{ \"manifest\": 1,\n  not JSON"]),
    ];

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
