// SPDX-License-Identifier: Apache-2.0
//! A server holds its store before it reads it (command line §5, "Why a store is refused"): a store that the check of holding refuses is refused so before its version is judged, opened with its settings or moved, and stays as it was; the check is handed no store that is newer than the next, not there, or in memory; and what SQLite meets as the store is held is its refusal.

use std::cell::Cell;
use std::path::PathBuf;

use kinegraph_store::{StoreRefusal, served};
use output::StoreRefused;
use settings::{Mode, Store};
use sqlite::{Connection, Fault};

use crate::journals::{journaled, listing};
use crate::shared::{PATIENT, folder};

/// The two moves of these tests, each making a table.
const MOVES: [&str; 2] = [
    "CREATE TABLE first (x INTEGER) STRICT",
    "CREATE TABLE second (x INTEGER) STRICT",
];

/// Returns the folder of the test `name`'s own and a store's file in it, in the rollback journal at `version`, and the store of that file.
fn journaled_store(name: &str, version: u32) -> (PathBuf, Store) {
    let at = folder(&format!("held-{name}"));
    let data = at.join("store.db");
    journaled(&data, version);
    (at, Store::Sqlite { data })
}

/// Returns a check of holding that refuses each store it is handed as one that the other runner has served.
fn other_runner() -> impl FnOnce(&mut Connection) -> Result<Option<StoreRefused>, Fault> + Copy {
    |_| Ok(Some(StoreRefused::OtherRunner))
}

/// A store that is refused as it is held is refused before it is read, opened with its settings or moved: a store that a server in development would move, and one that a server in production would refuse as `version`, are each `other_runner`, and each folder holds what it held, the store in the rollback journal at its version.
///
/// Scenario: a build of the two moves serves, in development, a store in the rollback journal at version 1, and, in production, another such store, each held by a check that refuses it as the other runner's.
///
/// Expected behavior:
/// - each is `store_refused` with `other_runner`;
/// - each store's folder holds the same files after as before, each with the same bytes: the store is not moved, its journal not changed, and no log is left beside it.
#[test]
fn a_store_refused_as_it_is_held_is_neither_read_opened_nor_moved() {
    let (in_development, development) = journaled_store("development", 1);
    let (in_production, production) = journaled_store("production", 1);
    let before = [listing(&in_development), listing(&in_production)];

    let refused = [
        (&development, Mode::Development),
        (&production, Mode::Production),
    ]
    .map(|(store, mode)| served(store, &MOVES, mode, PATIENT, other_runner()).map(|_| ()));

    let other = Err(StoreRefusal::Refused(StoreRefused::OtherRunner));
    assert_eq!(refused, [other.clone(), other]);
    assert_eq!([listing(&in_development), listing(&in_production)], before);
}

/// A store is held only where this build can read whether the other runner served it: the check is handed a store at the next version, and no store that is newer than the next, not there, or in memory.
///
/// Scenario: a build of the two moves serves, in development, a store at version 3, the next, one at version 5, a store that is not there, and a store in memory, each held by a check that counts how often it is handed a store and refuses each as the other runner's.
///
/// Expected behavior:
/// - the store at the next version is `other_runner`, and the check was handed it once;
/// - the store at version 5 is `version`, of a build at 2 and a store at 5; the store that was not there is made and moved, found at no version and left at 2; the store in memory is moved, left at 2; the check was handed none of the three.
#[test]
fn holding_is_handed_no_store_that_is_newer_than_the_next_not_there_or_in_memory() {
    let (_, next) = journaled_store("next", 3);
    let (_, newer) = journaled_store("newer", 5);
    let missing = Store::Sqlite {
        data: folder("held-missing").join("store.db"),
    };
    let handed = Cell::new(0);
    let counted = |connection: &mut Connection| {
        handed.set(handed.get() + 1);
        other_runner()(connection)
    };

    let at_next = served(&next, &MOVES, Mode::Development, PATIENT, counted).map(|_| ());
    let handed_the_next = handed.replace(0);
    let others = [&newer, &missing, &Store::Memory].map(|store| {
        served(store, &MOVES, Mode::Development, PATIENT, counted)
            .map(|opened| (opened.found, opened.left))
    });

    assert_eq!(
        at_next,
        Err(StoreRefusal::Refused(StoreRefused::OtherRunner))
    );
    assert_eq!(handed_the_next, 1);
    assert_eq!(
        others,
        [
            Err(StoreRefusal::Refused(StoreRefused::Version {
                server_version: 2,
                store_version: Some(5),
            })),
            Ok((None, 2)),
            Ok((None, 2)),
        ]
    );
    assert_eq!(handed.get(), 0);
}

/// What SQLite meets as a store is held is the refusal that it is at any stage: a lock held past the busy time is `in_use`, and a file that is no database `not_a_store`.
///
/// Scenario: a build of the two moves serves, in development, two stores in the rollback journal at version 1, held by a check that meets a lock held past the busy time, and by one that meets a file that is no database.
///
/// Expected behavior:
/// - the first is `store_refused` with `in_use`, and the second with `not_a_store`, with the store's path.
#[test]
fn what_sqlite_meets_as_a_store_is_held_is_its_refusal() {
    let (_, busy) = journaled_store("busy", 1);
    let (at, damaged) = journaled_store("damaged", 1);

    let refused = [
        served(&busy, &MOVES, Mode::Development, PATIENT, |_| {
            Err(Fault::Busy)
        })
        .map(|_| ()),
        served(&damaged, &MOVES, Mode::Development, PATIENT, |_| {
            Err(Fault::NotADatabase)
        })
        .map(|_| ()),
    ];

    let path = at.join("store.db").display().to_string();
    assert_eq!(
        refused,
        [
            Err(StoreRefusal::Refused(StoreRefused::InUse)),
            Err(StoreRefusal::Refused(StoreRefused::NotAStore { path })),
        ]
    );
}
