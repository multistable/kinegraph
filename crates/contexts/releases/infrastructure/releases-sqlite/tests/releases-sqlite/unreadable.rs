// SPDX-License-Identifier: Apache-2.0
//! A row that this adapter could not have written, as another tool may write one, is answered as unreadable, and never panics the adapter.

use std::num::NonZeroU8;

use access::Space;
use at_once::at_once;
use deployed_spaces::DeployedSpaces;
use kept_deployments::{KeptDeployments, NotKept, NotRead};
use kinegraph_releases_sqlite::Tables;

use crate::files::{connection, database, over, revision};
use crate::shared::PATIENT;

/// What one call answered, written so that the answers of every call compare as one.
#[derive(Debug, PartialEq, Eq)]
enum Answer {
    /// It answered: with a value, or, a keep, that it has moved.
    Answered,
    /// It answered that it is unavailable.
    Unavailable,
    /// It answered that what it keeps cannot be read.
    Unreadable,
}

/// Returns how `answer` reads: [`Answer::Answered`], [`Answer::Unavailable`] or [`Answer::Unreadable`], whichever port's it is.
fn answered<T, E: Into<Answer>>(answer: Option<Result<T, E>>) -> Answer {
    match answer.unwrap() {
        Ok(_) => Answer::Answered,
        Err(error) => error.into(),
    }
}

impl From<NotRead> for Answer {
    fn from(not_read: NotRead) -> Self {
        match not_read {
            NotRead::Unavailable => Self::Unavailable,
            NotRead::Unreadable => Self::Unreadable,
        }
    }
}

impl From<deployed_spaces::Unavailable> for Answer {
    fn from(deployed_spaces::Unavailable: deployed_spaces::Unavailable) -> Self {
        Self::Unavailable
    }
}

impl From<NotKept> for Answer {
    fn from(not_kept: NotKept) -> Self {
        match not_kept {
            NotKept::Unavailable => Self::Unavailable,
            NotKept::Unreadable => Self::Unreadable,
            NotKept::Moved => Self::Answered,
        }
    }
}

/// Returns what the adapter answers, on a database in which one deployment of `orders` was kept in `shop` and `written` was then run by another tool: what is live, the workflows, the spaces, and a keep over the deployment kept.
fn answers_after(name: &str, written: &str) -> [Answer; 4] {
    let path = database(name);
    let tables = Tables::new(connection(&path, PATIENT));
    let space: Space = "shop".parse().unwrap();
    let made = revision("orders", 1, "{}", &["{}"]);
    at_once(tables.keep(&space, &over(0, &[&made])))
        .unwrap()
        .unwrap();
    connection(&path, PATIENT).execute_batch(written).unwrap();
    [
        answered(at_once(tables.live(&space))),
        answered(at_once(tables.workflows(&space, None, NonZeroU8::MAX))),
        answered(at_once(tables.spaces())),
        answered(at_once(tables.keep(&space, &over(1, &[])))),
    ]
}

/// A row that no deployment writes is answered as unreadable by each call of the port that reads it, as unavailable by access's port, which tells no such row apart, and by no other call.
///
/// Scenario: on eight databases that each kept one deployment, another tool writes, past the tables' checks where it must: a document's text that is not UTF-8; a digest of a live revision not written as deployments §1 writes one; a live revision of no revision kept; a space's name that principals §1 does not admit; a deployment's number past 2³² − 1; a live revision of a workflow whose name is not of its form; a manifest of the kept revision at a place past the one after its last, and a manifest at its second place with the first gone. Then the adapter is asked what is live, the workflows, the spaces, and to keep a deployment over the one kept.
///
/// Expected behavior:
/// - the text that is not UTF-8: what is live is unreadable;
/// - the digest: what is live and the workflows are unreadable;
/// - the live revision of no revision kept: what is live is unreadable;
/// - the space's name: the spaces are unavailable;
/// - the number: what is live and the keep are unreadable;
/// - the workflow's name: what is live and the workflows are unreadable;
/// - each of the manifests' places: what is live is unreadable;
/// - every other call answers, and none panics.
#[test]
fn a_row_that_the_adapter_cannot_read_is_answered_as_unreadable() {
    use Answer::{Answered as Read, Unavailable, Unreadable as Not};
    let cases = [
        (
            "not-utf-8",
            "UPDATE releases_revisions SET document = CAST(x'ff' AS TEXT);",
            [Not, Read, Read, Read],
        ),
        (
            "digest",
            "PRAGMA ignore_check_constraints = ON; PRAGMA foreign_keys = OFF;
             UPDATE releases_live SET digest = 'sha256:none';",
            [Not, Not, Read, Read],
        ),
        (
            "live-of-none",
            "PRAGMA foreign_keys = OFF;
             UPDATE releases_live SET digest = 'sha256:2222222222222222222222222222222222222222222222222222222222222222';",
            [Not, Read, Read, Read],
        ),
        (
            "space",
            "INSERT INTO releases_deployments (space, number) VALUES ('Not A Space', 1);",
            [Read, Read, Unavailable, Read],
        ),
        (
            "number",
            "PRAGMA ignore_check_constraints = ON;
             INSERT INTO releases_deployments (space, number) VALUES ('shop', 4294967296);",
            [Not, Read, Read, Not],
        ),
        (
            "workflow",
            "INSERT INTO releases_revisions VALUES ('shop', 'Orders Two!', 'sha256:2222222222222222222222222222222222222222222222222222222222222222', '{}');
             INSERT INTO releases_live VALUES ('shop', 'Orders Two!', 'sha256:2222222222222222222222222222222222222222222222222222222222222222');",
            [Not, Not, Read, Read],
        ),
        (
            "gap",
            "INSERT INTO releases_manifests VALUES ('shop', 'orders', 'sha256:0101010101010101010101010101010101010101010101010101010101010101', 5, '{}');",
            [Not, Read, Read, Read],
        ),
        (
            "first-gone",
            "INSERT INTO releases_manifests VALUES ('shop', 'orders', 'sha256:0101010101010101010101010101010101010101010101010101010101010101', 1, '{}');
             DELETE FROM releases_manifests WHERE place = 0;",
            [Not, Read, Read, Read],
        ),
    ];

    for (name, written, expected) in cases {
        assert_eq!(answers_after(name, written), expected, "{name}");
    }
}
