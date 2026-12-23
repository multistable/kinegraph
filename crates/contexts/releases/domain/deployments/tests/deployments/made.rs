// SPDX-License-Identifier: Apache-2.0
//! What a deployment makes over what is live: the revisions that it states made live, and its changes (deployments §5, §6).

use graphs::{Name, WorkflowName};
use kinegraph_deployments::{Kept, Live, Revision, make};
use releases::{Change, Differs};
use serde_json::json;

use crate::{document, revision};

/// Returns the revision of the workflow `name`, whose transform gives `value`.
fn of(name: &str, value: i64) -> Revision {
    revision(&document(name, &json!(value)), &[])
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

    let made = make(&Live::default(), [stated.clone()]).unwrap();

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

    let made = make(&Live::new([before]), [stated.clone()]).unwrap();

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

/// A workflow whose live revision is the one stated is no change, and a workflow that is not stated stays as it is: this build does not prune.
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

    let same = make(&space, [again]).unwrap();
    let changed = make(&space, [of("refunds", 2)]).unwrap();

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
                } => workflow.as_str().to_owned(),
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

    let made = make(&Live::new([of("b", 1)]), stated).unwrap();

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

    let made = make(&Live::default(), [first.clone(), later.clone()]).unwrap();

    assert_eq!(
        made.changes(),
        [Change::Added {
            workflow: WorkflowName::written("refunds").unwrap(),
            revision: later.digest().clone(),
        }]
    );
    assert_eq!(made.revisions(), std::slice::from_ref(&later));
    let kept = |revision: &Revision, value: i64| Kept {
        workflow: revision.workflow().clone(),
        digest: revision.digest().clone(),
        document: document("refunds", &json!(value)).to_string(),
        manifests: Vec::new(),
    };
    let read = Live::read([&kept(&first, 1), &kept(&later, 2)]);
    assert_ne!(Live::new([first.clone()]), Live::new([later.clone()]));
    assert_eq!(
        Live::new([first, later.clone()]),
        Live::new([later.clone()])
    );
    assert_eq!(live(&read), live(&Live::new([later])));
}
