// SPDX-License-Identifier: Apache-2.0
//! What differs between two revisions of a workflow, in three lists (deployments §6).

use graphs::{KindAndVersion, Name};
use kinegraph_deployments::{Live, Prune, Revision, make};
use releases::{Change, Differs};
use serde_json::{Value, json};

use crate::{document, effect, naming, pay, paying, revision};

/// Returns what differs where `after` is made over `before`, or none where the change is no change of a revision.
fn differs(before: &Revision, after: &Revision) -> Option<Differs> {
    match make(&Live::new([before.clone()]), [after.clone()], Prune::Leave)
        .unwrap()
        .changes()
    {
        [
            Change::Changed {
                workflow: _,
                revision: _,
                differs,
            },
        ] => Some(differs.clone()),
        []
        | [
            Change::Added {
                workflow: _,
                revision: _,
            },
            ..,
        ]
        | [Change::Retired { workflow: _ }, ..]
        | [
            Change::Changed {
                workflow: _,
                revision: _,
                differs: _,
            },
            _,
            ..,
        ] => None,
    }
}

/// Returns `document` with the node `node` of `kind` after `make`.
fn with_node(mut document: Value, node: &str, kind: &str) -> Value {
    document["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id": node, "kind": kind}));
    document["edges"]
        .as_array_mut()
        .unwrap()
        .push(json!({"from": "make", "to": node}));
    document
}

/// A node that only one of the two documents has, or whose objects differ, is named by its id, in the order of the ids as text; a node that is the same in both is not.
///
/// Scenario: the revision that gives 1 and has the node `pay` is changed for one that gives 2, has no `pay`, and has a new transform `audit`; `start` is the same in both.
///
/// Expected behavior:
/// - `nodes` is `audit`, `make` and `pay`;
/// - `fields` is `edges`, whose list differs; `kinds` is `shop.pay@1`, which only the first names.
#[test]
fn a_node_only_one_has_or_whose_object_differs_is_named_by_its_id() {
    let manifest = pay("Pay an order.");
    let before = revision(&paying("refunds", &json!(1)), &[manifest]);
    let mut after = document("refunds", &json!(2));
    after["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id": "audit", "kind": "transform@1", "with": {"value": true}}));
    after["edges"]
        .as_array_mut()
        .unwrap()
        .push(json!({"from": "make", "to": "audit"}));

    let found = differs(&before, &revision(&after, &[]));

    assert_eq!(
        found,
        Some(Differs {
            nodes: ["audit", "make", "pay"]
                .map(|id| Name(id.to_owned()))
                .to_vec(),
            fields: vec!["edges".to_owned()],
            kinds: vec![KindAndVersion("shop.pay@1".to_owned())],
        })
    );
}

/// Each other field of the document that only one of the two has, or whose values differ, is named, in the order of the names as text; `nodes` is never one of them.
///
/// Scenario: a document with an `input_schema` is changed for one with none and with an `output`; its nodes and edges are the same.
///
/// Expected behavior:
/// - `fields` is `input_schema` and `output`;
/// - `nodes` and `kinds` are empty.
#[test]
fn another_field_that_differs_is_named() {
    let mut before = document("refunds", &json!(1));
    before["input_schema"] = json!({"type": "object"});
    let mut after = document("refunds", &json!(1));
    after["output"] = json!({"value": {"$expr": "steps.make.output.value"}});

    let found = differs(&revision(&before, &[]), &revision(&after, &[]));

    assert_eq!(
        found,
        Some(Differs {
            nodes: Vec::new(),
            fields: vec!["input_schema".to_owned(), "output".to_owned()],
            kinds: Vec::new(),
        })
    );
}

/// A kind that only one of the two revisions names, or whose manifest differs, is named with its version, by the kind's name as text and then by its version as text; a change to a manifest alone is a change of the revision.
///
/// Scenario: a revision with `shop.pay@1` is changed for one whose manifest of `shop.pay@1` has another description; for one that names `shop.ship@1` beside it, of the first manifest; and a revision that names no kind for one that names `shop.pay2@1`, `shop.pay@2`, `shop.pay.x@1`, `shop.pay@10` and `shop.pay@1`, in that order.
///
/// Expected behavior:
/// - the first change names `shop.pay@1` in `kinds`, and its `nodes` and `fields` are empty;
/// - the second names `shop.ship@1` in `kinds`, the node `ship` and the field `edges`;
/// - the third names in `kinds` `shop.pay@1`, `shop.pay@10`, `shop.pay@2`, `shop.pay.x@1` and `shop.pay2@1`, in that order: by the name first, so `shop.pay` stands before `shop.pay.x` and `shop.pay2`, where the whole text would put it after both; and a version as text, so `10` stands before `2`.
#[test]
fn a_kind_only_one_names_or_whose_manifest_differs_is_named() {
    let paid = paying("refunds", &json!(1));
    let mut ship = pay("Ship an order.");
    ship["kind"] = json!("shop.ship");
    let before = revision(&paid, &[pay("Pay an order.")]);

    let manifest = differs(&before, &revision(&paid, &[pay("Pay an order, once.")]));
    let kind = differs(
        &before,
        &revision(
            &with_node(paid.clone(), "ship", "shop.ship@1"),
            &[pay("Pay an order."), ship],
        ),
    );

    let five = [
        ("shop.pay2", "1"),
        ("shop.pay", "2"),
        ("shop.pay.x", "1"),
        ("shop.pay", "10"),
        ("shop.pay", "1"),
    ];
    let manifests: Vec<_> = (five.iter())
        .map(|(kind, version)| effect(kind, version, "Pay an order."))
        .collect();
    let many = differs(
        &revision(&document("refunds", &json!(1)), &[]),
        &revision(&naming("refunds", &json!(1), &five), &manifests),
    );

    assert_eq!(
        manifest,
        Some(Differs {
            nodes: Vec::new(),
            fields: Vec::new(),
            kinds: vec![KindAndVersion("shop.pay@1".to_owned())],
        })
    );
    assert_eq!(
        kind,
        Some(Differs {
            nodes: vec![Name("ship".to_owned())],
            fields: vec!["edges".to_owned()],
            kinds: vec![KindAndVersion("shop.ship@1".to_owned())],
        })
    );
    assert_eq!(
        many.map(|found| found.kinds),
        Some(
            [
                "shop.pay@1",
                "shop.pay@10",
                "shop.pay@2",
                "shop.pay.x@1",
                "shop.pay2@1"
            ]
            .map(|kind| KindAndVersion(kind.to_owned()))
            .to_vec()
        )
    );
}
