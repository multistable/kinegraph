// SPDX-License-Identifier: Apache-2.0
//! `checked_graph` answers the graph of one revision of a workflow, by its digest: its kept texts read one way, and checked by this build's check beside the manifests that it was kept with (deployments §1, §3).

use at_once::at_once;
use check::{Graph, LockFile, check, check_manifest, parse};
use kinegraph_deploying::{NotChecked, checked_graph};
use kinegraph_deployments::Kept;
use serde_json::{Value, json};

use crate::keeping::{Fault, Keeping};
use crate::{deploy, document, kept, shop};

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

/// Returns the document of `refunds`, which names `shop.pay@1`.
fn refunds() -> String {
    json!({
        "kinegraph": 1,
        "name": "refunds",
        "nodes": [{"id": "start", "kind": "on_start@1"}, {"id": "pay", "kind": "shop.pay@1"}],
        "edges": [{"from": "start", "to": "pay"}]
    })
    .to_string()
}

/// Returns what the check gives of `document` beside the lock file of `manifests`, each of which it takes, parsed apart from the use case.
fn checked(document: &str, manifests: &[&str]) -> Result<Graph, Vec<kinegraph_graphs::Finding>> {
    let taken = (manifests.iter()).map(|text| check_manifest(&parse(text, None).unwrap()).unwrap());
    check(
        &parse(document, None).unwrap(),
        &LockFile::of(taken).unwrap(),
    )
}

/// Returns what `checked_graph` answers of `kept`, kept in `shop` of `adapter`, asked by its workflow and its digest.
fn asked(adapter: &Keeping, kept: &Kept) -> Result<Graph, NotChecked> {
    at_once(checked_graph(
        adapter,
        &shop(),
        &kept.workflow,
        &kept.digest,
    ))
    .unwrap()
}

/// A kept revision's graph is the one that the check makes of its document beside the manifests that it was kept with, whether or not it is live.
///
/// Scenario: in `shop`, a revision of `refunds` that names `shop.pay@1` is deployed with that kind's manifest, written across lines, then a revision of `orders`, and then another of `refunds` with no manifest kind; `checked_graph` is asked for the first revision of `refunds` and for that of `orders`.
///
/// Expected behavior:
/// - each is the graph that the check makes of its document beside its manifests, parsed apart from the use case.
#[test]
fn a_kept_revision_s_graph_is_the_one_that_the_check_makes() {
    let adapter = Keeping::default();
    let manifest = format!("{:#}\n", pay());
    let first = kept("refunds", &refunds(), &[&manifest]);
    let orders_text = document("orders", &json!(1)).to_string();
    let orders = kept("orders", &orders_text, &[]);
    let later = kept("refunds", &document("refunds", &json!(2)).to_string(), &[]);
    deploy(&adapter, &shop(), std::slice::from_ref(&first));
    deploy(&adapter, &shop(), std::slice::from_ref(&orders));
    deploy(&adapter, &shop(), &[later]);

    assert_eq!(
        (asked(&adapter, &first), asked(&adapter, &orders)),
        (
            Ok(checked(&refunds(), &[&manifest]).unwrap()),
            Ok(checked(&orders_text, &[]).unwrap())
        )
    );
}

/// A revision that is not kept for the workflow asked, under the digest asked, in the space asked, is not found.
///
/// Scenario: a revision of `orders` and one of `refunds` are kept in `shop`; `checked_graph` is asked for `refunds` under a digest that names nothing kept, for `refunds` under the digest of `orders`' revision, and for `orders` in `north`.
///
/// Expected behavior:
/// - each is `NotFound`.
#[test]
fn a_revision_not_kept_for_its_workflow_under_its_digest_has_no_graph() {
    let adapter = Keeping::default();
    let orders = kept("orders", &document("orders", &json!(1)).to_string(), &[]);
    let refunds = kept("refunds", &document("refunds", &json!(1)).to_string(), &[]);
    deploy(&adapter, &shop(), &[orders.clone(), refunds.clone()]);
    let north = "north".parse().unwrap();
    let nothing = kept("refunds", "{}", &[]);

    assert_eq!(
        [
            asked(
                &adapter,
                &Kept {
                    digest: nothing.digest,
                    ..refunds.clone()
                }
            ),
            asked(
                &adapter,
                &Kept {
                    digest: orders.digest.clone(),
                    ..refunds
                }
            ),
            at_once(checked_graph(
                &adapter,
                &north,
                &orders.workflow,
                &orders.digest
            ))
            .unwrap(),
        ],
        [
            Err(NotChecked::NotFound),
            Err(NotChecked::NotFound),
            Err(NotChecked::NotFound)
        ]
    );
}

/// A revision whose document this build's check refuses beside the manifests that it was kept with is refused, with each of the check's findings: a kept manifest that the check refuses now is left out, so the document is refused at the node that names its kind.
///
/// Scenario: a revision of `refunds` whose document names `shop.pay@1` and `shop.mail@2` is kept in `shop` with a manifest of `shop.pay@1` whose shape the check does not take, and none of `shop.mail@2`; `checked_graph` is asked for it.
///
/// Expected behavior:
/// - the check gives two findings of the document beside an empty lock file;
/// - it is refused with those findings, both, in the check's order.
#[test]
fn a_revision_that_the_check_refuses_is_refused_with_its_findings() {
    let adapter = Keeping::default();
    let mut refused = pay();
    refused["shape"] = json!("ritual");
    let document = json!({
        "kinegraph": 1,
        "name": "refunds",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "pay", "kind": "shop.pay@1"},
            {"id": "mail", "kind": "shop.mail@2"}
        ],
        "edges": [{"from": "start", "to": "pay"}, {"from": "pay", "to": "mail"}]
    })
    .to_string();
    let revision = kept("refunds", &document, &[&refused.to_string()]);
    deploy(&adapter, &shop(), std::slice::from_ref(&revision));
    let findings = check(&parse(&document, None).unwrap(), &LockFile::empty()).unwrap_err();

    assert_eq!(findings.len(), 2, "{findings:?}");
    assert_eq!(
        asked(&adapter, &revision),
        Err(NotChecked::Refused(findings))
    );
}

/// Texts given back under a revision's digest that are not that revision's are a fault of the server's own, before the check and after it.
///
/// Scenario: in adapters of their own, revisions are kept in `shop`: a document that is no JSON; the texts of a revision of `orders` kept as `refunds`' under the digest that they make; the texts of `refunds` that give 1 under the digest of those that give 2; and a revision of `refunds` that names `shop.pay@1`, kept with that kind's manifest and one of `shop.ship@1`, which its document does not name, under the digest that the three texts make, which `Kept::revision` reads and the check takes, and which makes another digest once checked. `checked_graph` is asked for each as it was kept.
///
/// Expected behavior:
/// - each is `Unreadable`.
#[test]
fn texts_that_are_not_the_revision_kept_give_no_graph() {
    let orders = kept("orders", &document("orders", &json!(1)).to_string(), &[]);
    let first = kept("refunds", &document("refunds", &json!(1)).to_string(), &[]);
    let later = kept("refunds", &document("refunds", &json!(2)).to_string(), &[]);
    let mut ship = pay();
    ship["kind"] = json!("shop.ship");
    let unasked = kept(
        "refunds",
        &refunds(),
        &[&pay().to_string(), &ship.to_string()],
    );
    let astray = [
        kept("refunds", "{ \"kinegraph\": 1,\n  not JSON", &[]),
        Kept {
            workflow: first.workflow.clone(),
            ..orders
        },
        Kept {
            digest: later.digest,
            ..first
        },
        unasked,
    ];

    for revision in &astray {
        let adapter = Keeping::default();
        deploy(&adapter, &shop(), std::slice::from_ref(revision));

        assert_eq!(
            asked(&adapter, revision),
            Err(NotChecked::Unreadable),
            "{revision:?}"
        );
    }
}

/// What keeps the deployments answers as it can: unavailable where it did not serve the call, unreadable where it cannot read what it holds.
///
/// Scenario: `checked_graph` is asked for a revision of `refunds` in `shop` of an adapter that is unavailable at every call, and of one that cannot read what it keeps at every call.
///
/// Expected behavior:
/// - the first is `Unavailable`, the second `Unreadable`.
#[test]
fn a_store_that_does_not_answer_gives_no_graph() {
    let revision = kept("refunds", &document("refunds", &json!(1)).to_string(), &[]);

    assert_eq!(
        [
            asked(&Keeping::with(Fault::Unavailable), &revision),
            asked(&Keeping::with(Fault::Unreadable), &revision),
        ],
        [Err(NotChecked::Unavailable), Err(NotChecked::Unreadable)]
    );
}
