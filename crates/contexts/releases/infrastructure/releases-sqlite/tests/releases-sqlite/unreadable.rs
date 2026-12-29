// SPDX-License-Identifier: Apache-2.0
//! What the database holds and the adapter cannot read back as it was kept is answered as unreadable, and never panics the adapter: a row that this adapter could not have written, as another tool may write one, a table or a column that is gone, a damaged page, and a file that is no database.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::num::{NonZeroU8, NonZeroU32};

use access::Space;
use at_once::at_once;
use deployed_spaces::DeployedSpaces;
use graphs::{Digest, WorkflowName};
use kept_deployments::{KeptDeployments, NotKept, NotRead};
use kinegraph_releases_sqlite::Tables;
use releases::Workflow;

use crate::answer::Answer;
use crate::damaging::damaged_past_its_schema;
use crate::files::{connection, database};
use crate::kept::{over, revision};
use crate::shared::PATIENT;

/// Returns how `answer` reads: [`Answer::Answered`], [`Answer::Unavailable`] or [`Answer::Unreadable`], whichever port's it is.
fn answered<T, E: Into<Answer>>(answer: Option<Result<T, E>>) -> Answer {
    match answer.unwrap() {
        Ok(_) => Answer::Answered,
        Err(error) => error.into(),
    }
}

/// What the workflows and the live revision of `orders` were answered, each as the port gave it.
type Gave = (
    Result<Vec<Workflow>, NotRead>,
    Result<Option<Digest>, NotRead>,
);

/// Returns what the adapter answers, on a database in which one deployment of `orders` was kept in `shop` and `written` was then run by another tool: what is live, the revision kept, the workflows, the live revision of `orders`, the spaces, a keep over the deployment kept, and the deployment kept, read back by its number; and what the workflows and the live revision of `orders` gave, as the port gave them.
fn answers_after(name: &str, written: &str) -> ([Answer; 7], Gave) {
    let path = database(name);
    let tables = Tables::new(connection(&path, PATIENT));
    let space: Space = "shop".parse().unwrap();
    let made = revision("orders", 1, "{}", &["{}"]);
    at_once(tables.keep(&space, &over(0, &[&made])))
        .unwrap()
        .unwrap();
    connection(&path, PATIENT).execute_batch(written).unwrap();
    let asked = BTreeSet::from([(made.workflow.clone(), made.digest.clone())]);
    let listed = at_once(tables.workflows(&space, None, NonZeroU8::MAX)).unwrap();
    let live_of = at_once(tables.live_of(&space, &made.workflow)).unwrap();
    let answers = [
        answered(at_once(tables.live(&space))),
        answered(at_once(tables.revisions(&space, &asked))),
        answered(Some(listed.clone())),
        answered(Some(live_of.clone())),
        answered(at_once(tables.spaces())),
        answered(at_once(tables.keep(&space, &over(1, &[])))),
        answered(at_once(tables.deployment(&space, NonZeroU32::MIN))),
    ];
    (answers, (listed, live_of))
}

/// A row that no deployment writes is answered as unreadable by each call that reads it, access's port among them, and by no other call.
///
/// Scenario: on twenty databases that each kept one deployment, another tool writes, past the tables' checks where it must: a document's text that is not UTF-8; a value of another type than its column's, a workflow's name that is a BLOB in a table of live revisions made again with no types; a table of live revisions made again without its column of digests; a digest of a live revision not written as deployments §1 writes one; a live revision of no revision kept; a space's name that principals §1 does not admit; a deployment's number past 2³² − 1; a live revision of a workflow whose name is not of its form, and of one whose name is 64 letters; a manifest of the kept revision at a place past the one after its last, and a manifest at its second place with the first gone; the instant of the deployment kept written as no instant is; its `prune` 2; a label whose name principals §1 does not admit, and one whose text holds U+0000; evidence that is a list; its change of `orders` written as a retirement, though it holds a revision; a change of a workflow whose name is not of its form; and a name of what differs at the second place of a list with none at the first, and a node's name of 64 letters there. Then the adapter is asked what is live, the revision kept, the workflows, the live revision of `orders`, the spaces, to keep a deployment over the one kept, and the deployment kept.
///
/// Expected behavior:
/// - the text that is not UTF-8: what is live and the revision are unreadable;
/// - the BLOB: what is live and the workflows are unreadable, and the live revision of `orders` is none, since no row of it is kept;
/// - the column that is gone: what is live, the workflows and the live revision of `orders` are unreadable;
/// - the digest: what is live, the workflows and the live revision of `orders` are unreadable;
/// - the live revision of no revision kept: what is live is unreadable, since it cannot give it, and the workflows list `orders` with that digest, and the live revision of `orders` is that digest, since they read its name and its digest alone;
/// - the space's name: the spaces are unreadable;
/// - the number: what is live and the keep are unreadable;
/// - each workflow's name: what is live and the workflows are unreadable, and the live revision of `orders`, another workflow, is the digest of its revision kept;
/// - each of the manifests' places: what is live and the revision are unreadable;
/// - each of the nine rows of the deployment kept: the deployment is unreadable;
/// - every other call answers, and none panics.
#[test]
fn a_row_that_the_adapter_cannot_read_is_answered_as_unreadable() {
    let mut gave = BTreeMap::new();
    for (name, written, expected) in cases().into_iter().chain(whole_cases()) {
        let (answers, given) = answers_after(name, written);
        assert_eq!(answers, expected, "{name}");
        gave.insert(name, given);
    }
    assert_eq!(
        ["blob", "live-of-none", "workflow"].map(|name| gave.remove(name).unwrap()),
        given_as_they_stand()
    );
}

/// Returns the cases of [`a_row_that_the_adapter_cannot_read_is_answered_as_unreadable`] of what the port read before deployments were kept whole, each by its name, with what another tool writes and what each call then answers.
fn cases() -> [(&'static str, &'static str, [Answer; 7]); 11] {
    use Answer::{Answered as Read, Unreadable as Not};
    [
        (
            "not-utf-8",
            "UPDATE releases_revisions SET document = CAST(x'ff' AS TEXT);",
            [Not, Not, Read, Read, Read, Read, Read],
        ),
        (
            "blob",
            "DROP TABLE releases_live; CREATE TABLE releases_live (space, workflow, digest);
             INSERT INTO releases_live VALUES ('shop', x'ff00', 'sha256:0101010101010101010101010101010101010101010101010101010101010101');",
            [Not, Read, Not, Read, Read, Read, Read],
        ),
        (
            "column",
            "PRAGMA foreign_keys = OFF; DROP TABLE releases_live;
             CREATE TABLE releases_live (space TEXT NOT NULL, workflow TEXT NOT NULL, PRIMARY KEY (space, workflow)) STRICT;
             INSERT INTO releases_live VALUES ('shop', 'orders');",
            [Not, Read, Not, Not, Read, Read, Read],
        ),
        (
            "digest",
            "PRAGMA ignore_check_constraints = ON; PRAGMA foreign_keys = OFF;
             UPDATE releases_live SET digest = 'sha256:none';",
            [Not, Read, Not, Not, Read, Read, Read],
        ),
        (
            "live-of-none",
            "PRAGMA foreign_keys = OFF;
             UPDATE releases_live SET digest = 'sha256:2222222222222222222222222222222222222222222222222222222222222222';",
            [Not, Read, Read, Read, Read, Read, Read],
        ),
        (
            "space",
            "INSERT INTO releases_deployments (space, number) VALUES ('Not A Space', 1);",
            [Read, Read, Read, Read, Not, Read, Read],
        ),
        (
            "number",
            "PRAGMA ignore_check_constraints = ON;
             INSERT INTO releases_deployments (space, number) VALUES ('shop', 4294967296);",
            [Not, Read, Read, Read, Read, Not, Read],
        ),
        (
            "workflow",
            "INSERT INTO releases_revisions VALUES ('shop', 'Orders Two!', 'sha256:2222222222222222222222222222222222222222222222222222222222222222', '{}');
             INSERT INTO releases_live VALUES ('shop', 'Orders Two!', 'sha256:2222222222222222222222222222222222222222222222222222222222222222');",
            [Not, Read, Not, Read, Read, Read, Read],
        ),
        (
            "long-workflow",
            "INSERT INTO releases_revisions VALUES ('shop', 'wwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwww', 'sha256:2222222222222222222222222222222222222222222222222222222222222222', '{}');
             INSERT INTO releases_live VALUES ('shop', 'wwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwww', 'sha256:2222222222222222222222222222222222222222222222222222222222222222');",
            [Not, Read, Not, Read, Read, Read, Read],
        ),
        (
            "gap",
            "INSERT INTO releases_manifests VALUES ('shop', 'orders', 'sha256:0101010101010101010101010101010101010101010101010101010101010101', 5, '{}');",
            [Not, Not, Read, Read, Read, Read, Read],
        ),
        (
            "first-gone",
            "INSERT INTO releases_manifests VALUES ('shop', 'orders', 'sha256:0101010101010101010101010101010101010101010101010101010101010101', 1, '{}');
             DELETE FROM releases_manifests WHERE place = 0;",
            [Not, Not, Read, Read, Read, Read, Read],
        ),
    ]
}

/// Returns the cases of [`a_row_that_the_adapter_cannot_read_is_answered_as_unreadable`] of a deployment kept whole, each by its name, with what another tool writes and what each call then answers: the deployment alone is unreadable.
fn whole_cases() -> [(&'static str, &'static str, [Answer; 7]); 9] {
    use Answer::{Answered as Read, Unreadable as Not};
    [
        (
            "made-at",
            "UPDATE releases_made SET made_at = 'not an instant';",
            [Read, Read, Read, Read, Read, Read, Not],
        ),
        (
            "prune",
            "PRAGMA ignore_check_constraints = ON; UPDATE releases_made SET prune = 2;",
            [Read, Read, Read, Read, Read, Read, Not],
        ),
        (
            "label",
            "INSERT INTO releases_labels VALUES ('shop', 1, 'Not A Name', 'x');",
            [Read, Read, Read, Read, Read, Read, Not],
        ),
        (
            "label-text",
            "INSERT INTO releases_labels VALUES ('shop', 1, 'note', 'a' || char(0) || 'b');",
            [Read, Read, Read, Read, Read, Read, Not],
        ),
        (
            "evidence",
            "INSERT INTO releases_evidence VALUES ('shop', 1, '[]');",
            [Read, Read, Read, Read, Read, Read, Not],
        ),
        (
            "retired-with-a-revision",
            "UPDATE releases_changes SET change = 'retired';",
            [Read, Read, Read, Read, Read, Read, Not],
        ),
        (
            "changed-workflow",
            "INSERT INTO releases_changes VALUES ('shop', 1, 'Orders Two!', 'retired');",
            [Read, Read, Read, Read, Read, Read, Not],
        ),
        (
            "differs-gap",
            "UPDATE releases_changes SET change = 'changed';
             INSERT INTO releases_differs VALUES ('shop', 1, 'orders', 'nodes', 1, 'refund');",
            [Read, Read, Read, Read, Read, Read, Not],
        ),
        (
            "long-node",
            "UPDATE releases_changes SET change = 'changed';
             INSERT INTO releases_differs VALUES ('shop', 1, 'orders', 'nodes', 0, 'nnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnn');",
            [Read, Read, Read, Read, Read, Read, Not],
        ),
    ]
}

/// Returns what the workflows and the live revision of `orders` give in the cases of the BLOB, of the live revision of no revision kept, and of the workflow's name, as [`a_row_that_the_adapter_cannot_read_is_answered_as_unreadable`] expects.
fn given_as_they_stand() -> [Gave; 3] {
    let orders = WorkflowName::written("orders").unwrap();
    let none_kept = Digest::from_sha256([0x22; 32]);
    let kept = Digest::from_sha256([1; 32]);
    [
        (Err(NotRead::Unreadable), Ok(None)),
        (
            Ok(vec![Workflow {
                name: orders,
                revision: Some(none_kept.clone()),
            }]),
            Ok(Some(none_kept)),
        ),
        (Err(NotRead::Unreadable), Ok(Some(kept))),
    ]
}

/// A call over a column that is gone answers that what is kept cannot be read the first time and each time after, from an adapter that was open before the column went.
///
/// Scenario: an adapter keeps one deployment of `orders` in `shop`; another tool makes the table of live revisions again without its column of digests, and writes `orders` in it again; the adapter, open throughout, is asked for the space's workflows twice in a row.
///
/// Expected behavior:
/// - each answer is that what is kept cannot be read: the first, which meets the column gone as SQLite makes its statement again at a step, and the second, which meets it as the statement is made.
#[test]
fn a_column_that_is_gone_is_unreadable_each_time_it_is_asked() {
    let path = database("column-gone");
    let tables = Tables::new(connection(&path, PATIENT));
    let space: Space = "shop".parse().unwrap();
    at_once(tables.keep(&space, &over(0, &[&revision("orders", 1, "{}", &["{}"])])))
        .unwrap()
        .unwrap();
    connection(&path, PATIENT)
        .execute_batch(
            "PRAGMA foreign_keys = OFF; DROP TABLE releases_live;
             CREATE TABLE releases_live (space TEXT NOT NULL, workflow TEXT NOT NULL, PRIMARY KEY (space, workflow)) STRICT;
             INSERT INTO releases_live VALUES ('shop', 'orders');",
        )
        .unwrap();

    let first = at_once(tables.workflows(&space, None, NonZeroU8::MAX));
    let second = at_once(tables.workflows(&space, None, NonZeroU8::MAX));

    assert_eq!(
        (first, second),
        (
            Some(Err(NotRead::Unreadable)),
            Some(Err(NotRead::Unreadable))
        )
    );
}

/// Each call over a table that another tool dropped answers that what is kept cannot be read, and access's port that the spaces cannot be read.
///
/// Scenario: on a new database, another connection drops releases' ten tables, and the adapter is asked what is live, a revision, the workflows, the live revision of `orders`, the spaces and the deployment numbered 1, and to keep a deployment.
///
/// Expected behavior:
/// - each of the five reads of the port answers that what is kept cannot be read, and the keep so too;
/// - the spaces cannot be read.
#[test]
fn each_call_over_a_table_that_is_gone_is_unreadable() {
    let path = database("dropped");
    let tables = Tables::new(connection(&path, PATIENT));
    connection(&path, PATIENT)
        .execute_batch(
            "DROP TABLE releases_differs; DROP TABLE releases_changed_to;
             DROP TABLE releases_changes; DROP TABLE releases_evidence;
             DROP TABLE releases_labels; DROP TABLE releases_made;
             DROP TABLE releases_live; DROP TABLE releases_manifests;
             DROP TABLE releases_revisions; DROP TABLE releases_deployments;",
        )
        .unwrap();
    let space: Space = "shop".parse().unwrap();
    let made = revision("orders", 1, "{}", &[]);
    let asked = BTreeSet::from([(made.workflow.clone(), made.digest.clone())]);
    let after = WorkflowName::written("orders").unwrap();

    assert_eq!(
        (
            at_once(tables.live(&space)),
            at_once(tables.revisions(&space, &asked)),
            at_once(tables.workflows(&space, Some(&after), NonZeroU8::MAX)),
            at_once(tables.live_of(&space, &after)),
            at_once(tables.spaces()),
            at_once(tables.keep(&space, &over(0, &[&made]))),
            at_once(tables.deployment(&space, NonZeroU32::MIN)),
        ),
        (
            Some(Err(NotRead::Unreadable)),
            Some(Err(NotRead::Unreadable)),
            Some(Err(NotRead::Unreadable)),
            Some(Err(NotRead::Unreadable)),
            Some(Err(deployed_spaces::NotRead::Unreadable)),
            Some(Err(NotKept::Unreadable)),
            Some(Err(NotRead::Unreadable)),
        )
    );
}

/// Each call over a database whose pages past its schema's are damaged answers that what is kept cannot be read, and access's port that the spaces cannot be read.
///
/// Scenario: a database keeps one deployment, and every connection to it is closed, so that no write-ahead log is left; every page but those that hold its schema is overwritten with `0xff`; then an adapter is opened on it and asked what is live, the revision kept, the workflows, the live revision of `orders`, the spaces and the deployment kept, and to keep a deployment over the one kept.
///
/// Expected behavior:
/// - each of the five reads of the port answers that what is kept cannot be read, and the keep so too;
/// - the spaces cannot be read.
#[test]
fn each_call_over_a_damaged_page_is_unreadable() {
    let path = database("damaged");
    let space: Space = "shop".parse().unwrap();
    let made = revision("orders", 1, "{}", &["{}"]);
    {
        let tables = Tables::new(connection(&path, PATIENT));
        at_once(tables.keep(&space, &over(0, &[&made])))
            .unwrap()
            .unwrap();
    }
    damaged_past_its_schema(&path);
    let tables = Tables::new(connection(&path, PATIENT));
    let asked = BTreeSet::from([(made.workflow.clone(), made.digest.clone())]);

    assert_eq!(
        (
            at_once(tables.live(&space)),
            at_once(tables.revisions(&space, &asked)),
            at_once(tables.workflows(&space, None, NonZeroU8::MAX)),
            at_once(tables.live_of(&space, &made.workflow)),
            at_once(tables.spaces()),
            at_once(tables.keep(&space, &over(1, &[]))),
            at_once(tables.deployment(&space, NonZeroU32::MIN)),
        ),
        (
            Some(Err(NotRead::Unreadable)),
            Some(Err(NotRead::Unreadable)),
            Some(Err(NotRead::Unreadable)),
            Some(Err(NotRead::Unreadable)),
            Some(Err(deployed_spaces::NotRead::Unreadable)),
            Some(Err(NotKept::Unreadable)),
            Some(Err(NotRead::Unreadable)),
        )
    );
}

/// Each call over a file that is no database answers that what is kept cannot be read, and access's port that the spaces cannot be read.
///
/// Scenario: an adapter keeps one deployment; another connection moves the write-ahead log into the file and empties it, so that the adapter reads the file itself; the file's first 100 bytes, its header, are overwritten with 0; then the adapter, open throughout, is asked what is live, the revision kept, the workflows, the live revision of `orders`, the spaces and the deployment kept, and to keep a deployment over the one kept.
///
/// Expected behavior:
/// - each of the five reads of the port answers that what is kept cannot be read, and the keep so too;
/// - the spaces cannot be read.
#[test]
fn each_call_over_a_file_that_is_no_database_is_unreadable() {
    let path = database("no-database");
    let tables = Tables::new(connection(&path, PATIENT));
    let space: Space = "shop".parse().unwrap();
    let made = revision("orders", 1, "{}", &["{}"]);
    at_once(tables.keep(&space, &over(0, &[&made])))
        .unwrap()
        .unwrap();
    connection(&path, PATIENT)
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
        .unwrap();
    let mut file = fs::read(&path).unwrap();
    for byte in file.iter_mut().take(100) {
        *byte = 0;
    }
    fs::write(&path, file).unwrap();
    let asked = BTreeSet::from([(made.workflow.clone(), made.digest.clone())]);

    assert_eq!(
        (
            at_once(tables.live(&space)),
            at_once(tables.revisions(&space, &asked)),
            at_once(tables.workflows(&space, None, NonZeroU8::MAX)),
            at_once(tables.live_of(&space, &made.workflow)),
            at_once(tables.spaces()),
            at_once(tables.keep(&space, &over(1, &[]))),
            at_once(tables.deployment(&space, NonZeroU32::MIN)),
        ),
        (
            Some(Err(NotRead::Unreadable)),
            Some(Err(NotRead::Unreadable)),
            Some(Err(NotRead::Unreadable)),
            Some(Err(NotRead::Unreadable)),
            Some(Err(deployed_spaces::NotRead::Unreadable)),
            Some(Err(NotKept::Unreadable)),
            Some(Err(NotRead::Unreadable)),
        )
    );
}
