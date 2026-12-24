// SPDX-License-Identifier: Apache-2.0
//! The store that a server serves as it starts, by the table of versions §3, row by row, in each mode, over a build of two moves or fewer.

use std::fs;
use std::path::{Path, PathBuf};

use kinegraph_store::{Opened, StoreRefusal, served};
use output::StoreRefused;
use settings::{Mode, Store};
use sqlite::{Connection, forward, make, open, version};

use crate::shared::{PATIENT, folder};

/// The two moves of these tests, each making a table.
const MOVES: [&str; 2] = [
    "CREATE TABLE first (x INTEGER) STRICT",
    "CREATE TABLE second (x INTEGER) STRICT",
];

/// Both modes.
const MODES: [Mode; 2] = [Mode::Development, Mode::Production];

/// Returns the path of a store's file in a folder of the test `name`'s own, below a folder that is not there yet, and the store of that file.
fn store(name: &str) -> (PathBuf, Store) {
    let data = folder(&format!("served-{name}"))
        .join("kinegraph")
        .join("store.db");
    (data.clone(), Store::Sqlite { data })
}

/// Makes the file at `path`, with its folders, moved by the first `count` of the moves.
fn moved(path: &Path, count: usize) {
    let mut connection = make(path, PATIENT).unwrap();
    forward(&mut connection, &MOVES[..count]).unwrap();
}

/// Makes the file at `path`, with its folders, as SQLite makes a database where nothing asks it for the write-ahead log: in the rollback journal, at `version`.
pub(crate) fn journaled(path: &Path, version: u32) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let connection = Connection::open(path).unwrap();
    connection
        .pragma_update(None, "user_version", version)
        .unwrap();
}

/// Returns the versions that a store was found and left at, or its refusal.
fn versions(opened: Result<Opened, StoreRefusal>) -> Result<(Option<u32>, u32), StoreRefusal> {
    opened.map(|opened| (opened.found, opened.left))
}

/// Returns the version of the file at `path`, which is there.
fn at(path: &Path) -> u32 {
    version(&open(path, PATIENT).unwrap()).unwrap()
}

/// Returns how many tables the database that `connection` reaches holds.
fn tables(connection: &Connection) -> u32 {
    connection
        .query_row(
            "SELECT count(*) FROM sqlite_schema WHERE type = 'table'",
            [],
            |row| row.get(0),
        )
        .unwrap()
}

/// Returns `store_refused` with `version`, of a build at `server`, and the store at `store` where there is a store.
const fn unserved(server: u32, store: Option<u32>) -> StoreRefusal {
    StoreRefusal::Refused(StoreRefused::Version {
        server_version: server,
        store_version: store,
    })
}

/// A store at the build's version, or at the next, is served as it stands, in either mode, and nothing is moved.
///
/// Scenario: a build of the first move serves, in each mode, a store moved by the first move, and then one moved by both.
///
/// Expected behavior:
/// - the first is found and left at 1, and the second at 2, in each mode;
/// - each file stays at its version.
#[test]
fn a_store_at_the_build_s_version_or_the_next_is_served_as_it_stands() {
    for mode in MODES {
        let (own, own_store) = store(&format!("own-{mode:?}"));
        let (next, next_store) = store(&format!("next-{mode:?}"));
        moved(&own, 1);
        moved(&next, 2);

        let at_own = versions(served(&own_store, &MOVES[..1], mode, PATIENT));
        let at_next = versions(served(&next_store, &MOVES[..1], mode, PATIENT));

        assert_eq!(at_own, Ok((Some(1), 1)), "{mode:?}");
        assert_eq!(at_next, Ok((Some(2), 2)), "{mode:?}");
        assert_eq!((at(&own), at(&next)), (1, 2), "{mode:?}");
    }
}

/// A server in development makes a store that is not there, and moves one that is older, as `migrate` does.
///
/// Scenario: a build of the two moves serves, in development, a store whose file is in a folder that is not there; then a store moved by the first move.
///
/// Expected behavior:
/// - the first is made, found at no version and left at 2;
/// - the second is found at 1 and left at 2;
/// - each file is at 2, and the connection given back reaches the two tables.
#[test]
fn a_server_in_development_makes_and_moves_a_store_that_is_older_or_not_there() {
    let (missing, missing_store) = store("development-missing");
    let (older, older_store) = store("development-older");
    moved(&older, 1);

    let made = served(&missing_store, &MOVES, Mode::Development, PATIENT).unwrap();
    let moved_on = versions(served(&older_store, &MOVES, Mode::Development, PATIENT));

    assert_eq!((made.found, made.left), (None, 2));
    assert_eq!(tables(&made.connection), 2);
    assert_eq!(moved_on, Ok((Some(1), 2)));
    assert_eq!((at(&missing), at(&older)), (2, 2));
}

/// A server in production refuses a store that is not there, and one that is older, each as `version`, and makes and moves nothing.
///
/// Scenario: a build of the two moves serves, in production, a store whose file is in a folder that is not there; then a store moved by the first move.
///
/// Expected behavior:
/// - the first is `version`, the build at 2 and no store's version, and neither the file nor its folder is made;
/// - the second is `version`, the build at 2 and the store at 1, and the store stays at 1.
#[test]
fn a_server_in_production_refuses_a_store_that_is_older_or_not_there() {
    let (missing, missing_store) = store("production-missing");
    let (older, older_store) = store("production-older");
    moved(&older, 1);

    let not_there = versions(served(&missing_store, &MOVES, Mode::Production, PATIENT));
    let behind = versions(served(&older_store, &MOVES, Mode::Production, PATIENT));

    assert_eq!(not_there, Err(unserved(2, None)));
    assert!(!missing.parent().unwrap().exists());
    assert_eq!(behind, Err(unserved(2, Some(1))));
    assert_eq!(at(&older), 1);
}

/// A store newer than the next version is refused, in either mode, and left as it is.
///
/// Scenario: a build of no move serves, in each mode, a store moved by both moves.
///
/// Expected behavior:
/// - it is `version`, the build at 0 and the store at 2, in each mode;
/// - the store stays at 2.
#[test]
fn a_store_newer_than_the_next_is_refused_in_either_mode() {
    for mode in MODES {
        let (path, store) = store(&format!("newer-{mode:?}"));
        moved(&path, 2);

        let refused = versions(served(&store, &[], mode, PATIENT));

        assert_eq!(refused, Err(unserved(0, Some(2))), "{mode:?}");
        assert_eq!(at(&path), 2, "{mode:?}");
    }
}

/// A store in memory is made anew and moved by every move: it has no version to read.
///
/// Scenario: a build of the two moves serves, in development, a `memory` store.
///
/// Expected behavior:
/// - it is found at no version and left at 2, and reaches the two tables.
#[test]
fn a_store_in_memory_is_made_anew_and_moved_by_every_move() {
    let opened = served(&Store::Memory, &MOVES, Mode::Development, PATIENT).unwrap();

    assert_eq!((opened.found, opened.left), (None, 2));
    assert_eq!(tables(&opened.connection), 2);
}

/// A store whose connection does not keep a setting that it is given is not admitted, with that setting.
///
/// Scenario: a server in development serves the `sqlite` store at the empty path, which SQLite opens as a temporary database of its own, whose journal stays `delete`.
///
/// Expected behavior:
/// - it is `not_admitted`, with the empty path and the setting `journal_mode`.
#[test]
fn a_store_that_does_not_keep_its_journal_is_not_admitted_with_the_setting() {
    let store = Store::Sqlite {
        data: PathBuf::new(),
    };

    let refused = versions(served(&store, &MOVES, Mode::Development, PATIENT));

    assert_eq!(
        refused,
        Err(StoreRefusal::Refused(StoreRefused::NotAdmitted {
            path: String::new(),
            setting: Some("journal_mode"),
        }))
    );
}

/// A store that a server refuses is left as it was: its version is read through a connection that writes nothing, so that no setting of the store's connections is written into it, its journal among them.
///
/// Scenario: a server in production is started over an empty file, which SQLite reads as a database at version 0, then over a file kept in the rollback journal at version 0; a server in development over a file kept in the rollback journal at version 5, newer than the next.
///
/// Expected behavior:
/// - each is `version`, with the store's version: 0, 0, then 5;
/// - the bytes of each file are the same after as before.
#[test]
fn a_store_that_a_server_refuses_is_left_as_it_was() {
    let (empty, empty_store) = store("refused-empty");
    fs::create_dir_all(empty.parent().unwrap()).unwrap();
    fs::write(&empty, b"").unwrap();
    let (older, older_store) = store("refused-older");
    journaled(&older, 0);
    let (newer, newer_store) = store("refused-newer");
    journaled(&newer, 5);
    let before = [&empty, &older, &newer].map(|path| fs::read(path).unwrap());

    let refused = [
        (&empty_store, Mode::Production),
        (&older_store, Mode::Production),
        (&newer_store, Mode::Development),
    ]
    .map(|(store, mode)| versions(served(store, &MOVES, mode, PATIENT)));

    let unserved = |store_version| {
        Err(StoreRefusal::Refused(StoreRefused::Version {
            server_version: 2,
            store_version: Some(store_version),
        }))
    };
    assert_eq!(refused, [unserved(0), unserved(0), unserved(5)]);
    assert_eq!(
        [&empty, &older, &newer].map(|path| fs::read(path).unwrap()),
        before
    );
}
