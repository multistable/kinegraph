// SPDX-License-Identifier: Apache-2.0
//! Where the database does not answer, each call answers that it is unavailable, and nothing is kept: a keep, where another connection holds the write lock past the busy time, or where SQLite refuses one of its writes after others, or where a workflow's name is not of its form; every call, where SQLite fails it.

use std::collections::BTreeSet;
use std::num::NonZeroU8;

use access::Space;
use at_once::at_once;
use deployed_spaces::DeployedSpaces;
use graphs::WorkflowName;
use kept_deployments::{KeptDeployments, LiveKept, NotKept, NotRead};
use kinegraph_releases_sqlite::Tables;

use crate::files::{connection, database, over, revision};
use crate::shared::{HASTY, PATIENT};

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

/// Each call that SQLite fails answers that it is unavailable.
///
/// Scenario: on a new database, another connection drops releases' four tables, and the adapter is asked what is live, a revision, the workflows and the spaces, and to keep a deployment.
///
/// Expected behavior:
/// - each of the four reads answers that it is unavailable, and the keep that it is unavailable.
#[test]
fn each_call_that_sqlite_fails_is_unavailable() {
    let path = database("dropped");
    let tables = Tables::new(connection(&path, PATIENT));
    connection(&path, PATIENT)
        .execute_batch(
            "DROP TABLE releases_live; DROP TABLE releases_manifests;
             DROP TABLE releases_revisions; DROP TABLE releases_deployments;",
        )
        .unwrap();
    let space: Space = "shop".parse().unwrap();
    let made = revision("orders", 1, "{}", &[]);
    let asked = BTreeSet::from([(made.workflow.clone(), made.digest.clone())]);
    let after = WorkflowName("orders".to_owned());

    assert_eq!(
        (
            at_once(tables.live(&space)),
            at_once(tables.revisions(&space, &asked)),
            at_once(tables.workflows(&space, Some(&after), NonZeroU8::MAX)),
            at_once(tables.spaces()),
            at_once(tables.keep(&space, &over(0, &[&made]))),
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
        let kept = at_once(tables.keep(&space, &over(0, &[&revision(name, 1, "{}", &["{}"])])));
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
