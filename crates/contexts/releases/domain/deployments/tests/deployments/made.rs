// SPDX-License-Identifier: Apache-2.0
//! What a deployment makes over what is live: the revisions that it states made live, the workflows that it retires where it prunes, and its changes (deployments §2, §5, §6).

use graphs::{Name, WorkflowName};
use kinegraph_deployments::{Live, Prune, Revision, make};
use releases::{Change, Differs};
use serde_json::{Value, json};

use crate::{document, kept_written, revision};

/// Returns the revision of the workflow `name`, whose transform gives `value`.
fn of(name: &str, value: i64) -> Revision {
    revision(&document(name, &json!(value)), &[])
}

/// Returns the name of the workflow of each change, and the word of its change.
fn named(changes: &[Change]) -> Vec<(&str, &str)> {
    (changes.iter())
        .map(|change| match change {
            Change::Added {
                workflow,
                revision: _,
            } => (workflow.as_str(), "added"),
            Change::Retired { workflow } => (workflow.as_str(), "retired"),
            Change::Changed {
                workflow,
                revision: _,
                differs: _,
            } => (workflow.as_str(), "changed"),
        })
        .collect()
}

/// Returns the digests of what is live, each with its workflow's name.
fn live(made: &Live) -> Vec<(String, String)> {
    (made.revisions())
        .map(|(workflow, digest)| (workflow.as_str().to_owned(), digest.to_string()))
        .collect()
}

/// A workflow that has no live revision is added, and the revision stated becomes its live one.
///
/// Scenario: a revision of `refunds` is made over a space where nothing is live.
///
/// Expected behavior:
/// - the one change is `refunds` added, with the revision's digest;
/// - the revision is made live, and is all that is live.
#[test]
fn a_workflow_with_no_live_revision_is_added() {
    let stated = of("refunds", 1);

    let made = make(&Live::default(), [stated.clone()], Prune::Leave).unwrap();

    assert_eq!(
        made.changes(),
        [Change::Added {
            workflow: WorkflowName::written("refunds").unwrap(),
            revision: stated.digest().clone(),
        }]
    );
    assert_eq!(made.revisions(), std::slice::from_ref(&stated));
    assert_eq!(made.live(), &Live::new([stated]));
}

/// A workflow whose live revision is another is changed, with what differs between the two, and the revision stated becomes its live one.
///
/// Scenario: a revision of `refunds` whose transform gives 2 is made where the one that gives 1 is live.
///
/// Expected behavior:
/// - the one change is `refunds` changed, with the new revision's digest, and the node `make` as all that differs;
/// - the new revision is made live in place of the other.
#[test]
fn a_workflow_whose_live_revision_is_another_is_changed() {
    let (before, stated) = (of("refunds", 1), of("refunds", 2));

    let made = make(&Live::new([before]), [stated.clone()], Prune::Leave).unwrap();

    assert_eq!(
        made.changes(),
        [Change::Changed {
            workflow: WorkflowName::written("refunds").unwrap(),
            revision: stated.digest().clone(),
            differs: Differs {
                nodes: vec![Name("make".to_owned())],
                fields: Vec::new(),
                kinds: Vec::new(),
            },
        }]
    );
    assert_eq!(made.revisions(), std::slice::from_ref(&stated));
    assert_eq!(made.live(), &Live::new([stated]));
}

/// A workflow whose live revision is the one stated is no change, and a workflow that is not stated stays as it is where the deployment does not prune.
///
/// Scenario: over a space where `orders` and `refunds` are live, a deployment states `refunds`'s live revision again, from a document written another way; another states `refunds` changed and leaves `orders` out.
///
/// Expected behavior:
/// - the first makes no change and makes nothing live, and leaves what is live as it was;
/// - the second changes `refunds` alone, and `orders` stays live.
#[test]
fn a_revision_live_already_is_no_change_and_what_is_not_stated_stays() {
    let space = Live::new([of("orders", 1), of("refunds", 1)]);
    let again = crate::written(
        &document("refunds", &json!(1))
            .to_string()
            .replace("\"value\":1", "\"value\":1.0"),
        &[],
    );

    let same = make(&space, [again], Prune::Leave).unwrap();
    let changed = make(&space, [of("refunds", 2)], Prune::Leave).unwrap();

    assert_eq!((same.changes(), same.revisions()), (&[][..], &[][..]));
    assert_eq!(same.live(), &space);
    assert_eq!(
        (changed.changes().iter())
            .map(|change| match change {
                Change::Added {
                    workflow,
                    revision: _,
                }
                | Change::Changed {
                    workflow,
                    revision: _,
                    differs: _,
                }
                | Change::Retired { workflow } => workflow.as_str().to_owned(),
            })
            .collect::<Vec<_>>(),
        ["refunds"]
    );
    assert_eq!(
        live(changed.live()),
        [
            ("orders".to_owned(), of("orders", 1).digest().to_string()),
            ("refunds".to_owned(), of("refunds", 2).digest().to_string()),
        ]
    );
}

/// The changes, and the revisions made live, stand in the order of their workflows' names, however the deployment states them (deployments §7).
///
/// Scenario: over a space where `b` is live, a deployment states `c` and `a`, which are new, and `b` changed, in the order `c`, `b`, `a`.
///
/// Expected behavior:
/// - the changes are `a` added, `b` changed and `c` added, in that order;
/// - the revisions made live are those of `a`, `b` and `c`, in that order.
#[test]
fn the_changes_stand_in_the_order_of_their_workflows_names() {
    let stated = [of("c", 1), of("b", 2), of("a", 1)];

    let made = make(&Live::new([of("b", 1)]), stated, Prune::Leave).unwrap();

    let names: Vec<(&str, &str)> = (made.changes().iter())
        .map(|change| match change {
            Change::Added {
                workflow,
                revision: _,
            } => (workflow.as_str(), "added"),
            Change::Changed {
                workflow,
                revision: _,
                differs: _,
            } => (workflow.as_str(), "changed"),
            Change::Retired { workflow } => (workflow.as_str(), "retired"),
        })
        .collect();
    assert_eq!(names, [("a", "added"), ("b", "changed"), ("c", "added")]);
    assert_eq!(
        (made.revisions().iter())
            .map(|revision| revision.workflow().as_str())
            .collect::<Vec<_>>(),
        ["a", "b", "c"]
    );
}

/// Of two revisions of one workflow given to be made, the later stands, so a workflow has one live revision at most; the judgment before refuses two of one name (deployments §8, `name_twice`).
///
/// Scenario: over an empty space, the revisions of `refunds` that give 1 and then 2 are given to be made; and the two are given as what is live, in the same order, as revisions and as the texts that they were kept as.
///
/// Expected behavior:
/// - one change, `refunds` added with the revision that gives 2, which alone is made live;
/// - what is live of the two is that revision, given either way;
/// - what is live of either alone is not what is live of the other, since the two differ in their digests.
#[test]
fn of_two_revisions_of_one_workflow_the_later_stands() {
    let (first, later) = (of("refunds", 1), of("refunds", 2));

    let made = make(
        &Live::default(),
        [first.clone(), later.clone()],
        Prune::Leave,
    )
    .unwrap();

    assert_eq!(
        made.changes(),
        [Change::Added {
            workflow: WorkflowName::written("refunds").unwrap(),
            revision: later.digest().clone(),
        }]
    );
    assert_eq!(made.revisions(), std::slice::from_ref(&later));
    let as_kept =
        |value: i64| kept_written(&document("refunds", &json!(value)), &[], Value::to_string);
    let read = Live::read([&as_kept(1), &as_kept(2)]);
    assert_ne!(Live::new([first.clone()]), Live::new([later.clone()]));
    assert_eq!(
        Live::new([first, later.clone()]),
        Live::new([later.clone()])
    );
    assert_eq!(live(&read), live(&Live::new([later])));
}

/// A pruning deployment retires each live workflow that it does not state, and each retired change names its workflow and no revision, in the order of the workflows' names with the other changes (deployments §2, §7).
///
/// Scenario: over a space where `a`, `c` and `e` are live, a pruning deployment states `b`, new, and `c`, changed.
///
/// Expected behavior:
/// - the changes are `a` retired, `b` added, `c` changed and `e` retired, in that order;
/// - each retired change is `Change::Retired`, which holds its workflow alone;
/// - the revisions made live are those of `b` and `c`, and what is live after is `b` and `c` alone.
#[test]
fn a_pruning_deployment_retires_each_live_workflow_that_it_does_not_state() {
    let space = Live::new([of("a", 1), of("c", 1), of("e", 1)]);
    let stated = [of("b", 1), of("c", 2)];

    let made = make(&space, stated.clone(), Prune::Retire).unwrap();

    assert_eq!(
        named(made.changes()),
        [
            ("a", "retired"),
            ("b", "added"),
            ("c", "changed"),
            ("e", "retired")
        ]
    );
    assert_eq!(
        made.changes()[0],
        Change::Retired {
            workflow: WorkflowName::written("a").unwrap()
        }
    );
    assert_eq!(made.revisions(), stated);
    assert_eq!(made.live(), &Live::new(stated));
}

/// A deployment that does not prune retires nothing, whatever it leaves out.
///
/// Scenario: over a space where `a`, `c` and `e` are live, a deployment that does not prune states `b`, new, and `c`, changed.
///
/// Expected behavior:
/// - the changes are `b` added and `c` changed, and none is retired;
/// - `a` and `e` stay live, beside `b` and `c`'s new revision.
#[test]
fn a_deployment_that_does_not_prune_retires_nothing() {
    let space = Live::new([of("a", 1), of("c", 1), of("e", 1)]);

    let made = make(&space, [of("b", 1), of("c", 2)], Prune::Leave).unwrap();

    assert_eq!(named(made.changes()), [("b", "added"), ("c", "changed")]);
    assert_eq!(
        made.live(),
        &Live::new([of("a", 1), of("b", 1), of("c", 2), of("e", 1)])
    );
}

/// An empty pruning deployment retires every live workflow, and leaves nothing live.
///
/// Scenario: over a space where `orders` and `refunds` are live, a pruning deployment states no workflow; and the same over a space where nothing is live.
///
/// Expected behavior:
/// - the first retires `orders` and `refunds`, in that order, makes nothing live and leaves nothing live;
/// - the second makes no change.
#[test]
fn an_empty_pruning_deployment_retires_every_live_workflow() {
    let space = Live::new([of("refunds", 1), of("orders", 1)]);

    let made = make(&space, [], Prune::Retire).unwrap();
    let over_nothing = make(&Live::default(), [], Prune::Retire).unwrap();

    assert_eq!(
        named(made.changes()),
        [("orders", "retired"), ("refunds", "retired")]
    );
    assert_eq!(made.revisions(), &[][..]);
    assert_eq!(made.live(), &Live::default());
    assert_eq!(over_nothing.changes(), &[][..]);
}

/// A retired workflow stated again by a later deployment is added, as a workflow with no live revision is, though the space keeps its earlier revision.
///
/// Scenario: over a space where `orders` and `refunds` are live, a pruning deployment states `refunds` alone; over what it leaves, a deployment that does not prune states `orders`'s earlier revision again.
///
/// Expected behavior:
/// - the first retires `orders`;
/// - the second adds `orders`, with that revision's digest, and makes it live again.
#[test]
fn a_retired_workflow_made_live_again_is_added() {
    let orders = of("orders", 1);
    let space = Live::new([orders.clone(), of("refunds", 1)]);

    let pruned = make(&space, [of("refunds", 1)], Prune::Retire).unwrap();
    let again = make(pruned.live(), [orders.clone()], Prune::Leave).unwrap();

    assert_eq!(named(pruned.changes()), [("orders", "retired")]);
    assert_eq!(
        again.changes(),
        [Change::Added {
            workflow: WorkflowName::written("orders").unwrap(),
            revision: orders.digest().clone(),
        }]
    );
    assert_eq!(again.live(), &space);
}
