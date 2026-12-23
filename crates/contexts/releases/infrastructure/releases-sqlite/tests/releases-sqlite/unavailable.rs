// SPDX-License-Identifier: Apache-2.0
//! A call answers that it is unavailable where it is not served for any cause but what the database holds, and a keep then keeps nothing: each call, where SQLite interrupts it; a keep, where another connection holds the write lock past the busy time, or where SQLite refuses one of its writes after others. A keep answers so too where the adapter refuses it itself: where a workflow's name is not of its form, or where the space's last number is the largest, after which there is none.

use std::collections::BTreeSet;
use std::num::{NonZeroU8, NonZeroU32};

use access::Space;
use at_once::at_once;
use deployed_spaces::DeployedSpaces;
use graphs::WorkflowName;
use kept_deployments::{KeptDeployments, LiveKept, NotKept, NotRead};
use kinegraph_releases_sqlite::Tables;

use crate::files::{connection, database, over, revision};
use crate::shared::{HASTY, PATIENT};

/// Each call that SQLite interrupts answers that it is unavailable, and access's port that the spaces are unavailable.
///
/// Scenario: on a database in which one deployment of `orders` was kept in `shop`, an adapter is given a connection whose progress handler asks SQLite to interrupt each statement at its first step; it is asked what is live, the revision kept, the workflows and the spaces, and to keep a deployment over the one kept.
///
/// Expected behavior:
/// - each of the three reads of the port answers that it is unavailable, and the keep so too;
/// - the spaces are unavailable.
#[test]
fn each_call_that_sqlite_interrupts_is_unavailable() {
    let path = database("interrupted");
    let space: Space = "shop".parse().unwrap();
    let made = revision("orders", 1, "{}", &["{}"]);
    at_once(Tables::new(connection(&path, PATIENT)).keep(&space, &over(0, &[&made])))
        .unwrap()
        .unwrap();
    let mut own = connection(&path, PATIENT);
    own.progress_handler(1, Some(|| true)).unwrap();
    let tables = Tables::new(own);
    let asked = BTreeSet::from([(made.workflow.clone(), made.digest.clone())]);

    assert_eq!(
        (
            at_once(tables.live(&space)),
            at_once(tables.revisions(&space, &asked)),
            at_once(tables.workflows(&space, None, NonZeroU8::MAX)),
            at_once(tables.spaces()),
            at_once(tables.keep(&space, &over(1, &[]))),
        ),
        (
            Some(Err(NotRead::Unavailable)),
            Some(Err(NotRead::Unavailable)),
            Some(Err(NotRead::Unavailable)),
            Some(Err(deployed_spaces::Unavailable)),
            Some(Err(NotKept::Unavailable)),
        )
    );
}

/// A keep that waits past its busy time for the write lock is unavailable, keeps nothing, and the reads answer meanwhile.
///
/// Scenario: an adapter's connection, with a short busy time, is opened to a new database; a second connection begins a transaction that takes the write lock, and holds it; the adapter is asked to keep a deployment, and what is live; then the second connection rolls back, and the adapter is asked what is live again.
///
/// Expected behavior:
/// - the keep answers that it is unavailable;
/// - what is live is answered while the lock is held, since a writer does not stop a reader in the write-ahead log: no deployment and no live revision;
/// - once the lock is let go, nothing of the keep was kept.
#[test]
fn a_keep_that_waits_past_its_busy_time_is_unavailable_and_keeps_nothing() {
    let path = database("held");
    let tables = Tables::new(connection(&path, HASTY));
    let holder = connection(&path, PATIENT);
    holder.execute_batch("BEGIN IMMEDIATE").unwrap();
    let space: Space = "shop".parse().unwrap();
    let nothing = LiveKept {
        last: None,
        revisions: Vec::new(),
    };

    assert_eq!(
        (
            at_once(tables.keep(&space, &over(0, &[&revision("orders", 1, "{}", &[])]))),
            at_once(tables.live(&space)),
        ),
        (Some(Err(NotKept::Unavailable)), Some(Ok(nothing.clone())))
    );
    holder.execute_batch("ROLLBACK").unwrap();
    assert_eq!(at_once(tables.live(&space)), Some(Ok(nothing)));
}

/// A keep over a space whose last number is 2³² − 1, after which there is none, is unavailable and keeps nothing, and what is live reads that number.
///
/// Scenario: on a new database, another tool keeps in `shop` a deployment numbered 2³² − 1, which the tables admit; the adapter is asked what is live, then to keep a deployment over that number, then what is live again.
///
/// Expected behavior:
/// - what is live has 2³² − 1 as its last number, and no live revision, before the keep and after it;
/// - the keep answers that it is unavailable;
/// - no revision is live after the keep: nothing of it was kept.
#[test]
fn a_keep_over_the_largest_number_is_unavailable_and_keeps_nothing() {
    let path = database("largest");
    connection(&path, PATIENT)
        .execute_batch(
            "INSERT INTO releases_deployments (space, number) VALUES ('shop', 4294967295);",
        )
        .unwrap();
    let tables = Tables::new(connection(&path, PATIENT));
    let space: Space = "shop".parse().unwrap();
    let live = |tables: &Tables| at_once(tables.live(&space));
    let none_live = Some(Ok(LiveKept {
        last: NonZeroU32::new(u32::MAX),
        revisions: Vec::new(),
    }));

    let before = live(&tables);
    let kept = at_once(tables.keep(
        &space,
        &over(u32::MAX, &[&revision("orders", 1, "{}", &[])]),
    ));

    assert_eq!(before, none_live);
    assert_eq!(kept, Some(Err(NotKept::Unavailable)));
    assert_eq!(live(&tables), none_live);
}

/// A keep that SQLite refuses part of the way through keeps nothing of it.
///
/// Scenario: on a new database, another connection makes a trigger that refuses every write of a live revision; the adapter is asked to keep a deployment over none in one space, which writes the deployment and its revision before the live revision; then it is asked what is live.
///
/// Expected behavior:
/// - the keep answers that it is unavailable;
/// - what is live has no last deployment and no revision: the deployment written before the refusal was not kept.
#[test]
fn a_keep_whose_live_revision_sqlite_refuses_keeps_nothing() {
    let path = database("refused-part-way");
    let tables = Tables::new(connection(&path, PATIENT));
    connection(&path, PATIENT)
        .execute_batch(
            "CREATE TRIGGER refused BEFORE INSERT ON releases_live \
             BEGIN SELECT RAISE(ABORT, 'refused'); END;",
        )
        .unwrap();
    let space: Space = "shop".parse().unwrap();

    let kept = at_once(tables.keep(&space, &over(0, &[&revision("orders", 1, "{}", &[])])));

    assert_eq!(kept, Some(Err(NotKept::Unavailable)));
    assert_eq!(
        at_once(tables.live(&space)),
        Some(Ok(LiveKept {
            last: None,
            revisions: Vec::new(),
        }))
    );
}

/// A keep of a revision whose workflow's name is not of its form keeps nothing, since the adapter's reads would refuse the name.
///
/// Scenario: on a new database, the adapter is asked to keep a deployment over none in one space, of a revision of each of four workflows' names that graphs' format does not admit: `Orders`, the empty name, `orders--two` and `orders_two`; then it is asked what is live.
///
/// Expected behavior:
/// - each keep answers that it is unavailable;
/// - what is live has no last deployment and no revision.
#[test]
fn a_keep_of_a_workflow_named_not_as_its_form_keeps_nothing() {
    let tables = Tables::new(connection(&database("named-not-as-its-form"), PATIENT));
    let space: Space = "shop".parse().unwrap();

    for name in ["Orders", "", "orders--two", "orders_two"] {
        let mut made = revision("orders", 1, "{}", &["{}"]);
        made.workflow = WorkflowName(name.to_owned());
        let kept = at_once(tables.keep(&space, &over(0, &[&made])));
        assert_eq!(kept, Some(Err(NotKept::Unavailable)), "{name:?}");
    }
    assert_eq!(
        at_once(tables.live(&space)),
        Some(Ok(LiveKept {
            last: None,
            revisions: Vec::new(),
        }))
    );
}
