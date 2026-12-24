// SPDX-License-Identifier: Apache-2.0
//! A store reached, made and moved by two moves, and each way in which it is refused that a test can plant (versions §3, command line §5).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;

use kinegraph_store::{Opened, StoreRefusal, migrate};
use output::{MoveNotMade, StoreRefused};
use settings::Store;
use sqlite::{Connection, forward, make, open, version, write};

use crate::journals::journaled;
use crate::shared::{HASTY, PATIENT, folder};

/// The two moves of these tests: the first makes a table and another that references it, the second makes a third.
const MOVES: [&str; 2] = [
    "CREATE TABLE parent (id INTEGER PRIMARY KEY) STRICT; CREATE TABLE child (id INTEGER PRIMARY KEY, parent INTEGER NOT NULL REFERENCES parent (id)) STRICT",
    "CREATE TABLE unrelated (x INTEGER) STRICT",
];

/// Returns the path of a store's file in a folder of the test `name`'s own, below a folder that is not there yet, and the store of that file.
fn store(name: &str) -> (PathBuf, Store) {
    let data = folder(&format!("store-{name}"))
        .join("kinegraph")
        .join("store.db");
    (data.clone(), Store::Sqlite { data })
}

/// Returns the versions that a store was found and left at, or its refusal.
fn versions(migrated: Result<Opened, StoreRefusal>) -> Result<(Option<u32>, u32), StoreRefusal> {
    migrated.map(|opened| (opened.found, opened.left))
}

/// Returns the names of the tables of the database that `connection` reaches, in their order.
fn tables(connection: &Connection) -> Vec<String> {
    let mut statement = connection
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY name")
        .unwrap();
    let names = statement.query_map([], |row| row.get(0)).unwrap();
    names.map(Result::unwrap).collect()
}

/// Returns a connection to the file at `path`, which is there.
fn opened(path: &Path) -> Connection {
    open(path, PATIENT).unwrap()
}

/// Returns a connection to the file at `path`, made with its folders where it is missing, and moved by the first `count` of the moves.
fn moved(path: &Path, count: usize) -> Connection {
    let mut connection = make(path, PATIENT).unwrap();
    forward(&mut connection, &MOVES[..count]).unwrap();
    connection
}

/// A store whose file is missing is made, with the folders above it, and moved to the count of the moves; the version found is left out.
///
/// Scenario: a store whose file is in a folder that is not there is migrated by the two moves.
///
/// Expected behavior:
/// - no version is found, and 2 is left;
/// - the connection given back reaches the file, at version 2, with the three tables.
#[test]
fn a_missing_store_is_made_and_moved_to_the_count_of_the_moves() {
    let (path, store) = store("missing");

    let opened = migrate(&store, &MOVES, PATIENT).unwrap();

    assert_eq!((opened.found, opened.left), (None, 2));
    assert!(path.is_file());
    assert_eq!(version(&opened.connection), Ok(2));
    assert_eq!(tables(&opened.connection), ["child", "parent", "unrelated"]);
}

/// A store that is older is moved to the count of the moves, and one at it is left as it is; each says the version that it was found at.
///
/// Scenario: a store moved by the first move is migrated by the two; then migrated again.
///
/// Expected behavior:
/// - the first finds 1 and leaves 2;
/// - the second finds 2 and leaves 2.
#[test]
fn an_older_store_is_moved_and_one_at_the_count_is_left() {
    let (path, store) = store("older");
    drop(moved(&path, 1));

    let first = versions(migrate(&store, &MOVES, PATIENT));
    let again = versions(migrate(&store, &MOVES, PATIENT));

    assert_eq!(first, Ok((Some(1), 2)));
    assert_eq!(again, Ok((Some(2), 2)));
}

/// A store that is newer than the count of the moves is refused as `version`, and left as it is.
///
/// Scenario: a store moved by both moves is migrated by the first alone.
///
/// Expected behavior:
/// - it is `version`, the build at 1 and the store at 2;
/// - the store stays at 2.
#[test]
fn a_newer_store_is_refused_as_its_version() {
    let (path, store) = store("newer");
    drop(moved(&path, 2));

    let migrated = versions(migrate(&store, &MOVES[..1], PATIENT));

    assert_eq!(
        migrated,
        Err(StoreRefusal::Refused(StoreRefused::Version {
            server_version: 1,
            store_version: Some(2),
        }))
    );
    assert_eq!(version(&opened(&path)), Ok(2));
}

/// A store newer than the count of the moves is refused as its version is read, and its bytes are left as they were: it is not given the write-ahead log first.
///
/// Scenario: a file kept in the rollback journal at version 5 is migrated by both moves.
///
/// Expected behavior:
/// - it is `version`, the build at 2 and the store at 5;
/// - the file's bytes are the same after as before.
#[test]
fn a_newer_store_in_the_rollback_journal_is_refused_with_its_bytes_unchanged() {
    let (path, store) = store("newer-journaled");
    journaled(&path, 5);
    let before = fs::read(&path).unwrap();

    let migrated = versions(migrate(&store, &MOVES, PATIENT));

    assert_eq!(
        migrated,
        Err(StoreRefusal::Refused(StoreRefused::Version {
            server_version: 2,
            store_version: Some(5),
        }))
    );
    assert_eq!(fs::read(&path).unwrap(), before);
}

/// A store in memory is refused, since no other invocation reaches it.
///
/// Scenario: a `memory` store is migrated.
///
/// Expected behavior:
/// - it is `memory`.
#[test]
fn a_store_in_memory_is_refused() {
    let migrated = versions(migrate(&Store::Memory, &MOVES, PATIENT));

    assert_eq!(migrated, Err(StoreRefusal::Refused(StoreRefused::Memory)));
}

/// A file that is not a SQLite database is refused as no store, with its path, and left as it is.
///
/// Scenario: a file that holds a line of text is migrated.
///
/// Expected behavior:
/// - it is `not_a_store`, with the file's path;
/// - the file still holds the line.
#[test]
fn a_file_that_is_no_database_is_refused_as_no_store() {
    let (path, store) = store("no-database");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(
        &path,
        "not a database, but a line of text written well past the length of a header of one\n"
            .repeat(2),
    )
    .unwrap();

    let migrated = versions(migrate(&store, &MOVES, PATIENT));

    assert_eq!(
        migrated,
        Err(StoreRefusal::Refused(StoreRefused::NotAStore {
            path: path.display().to_string(),
        }))
    );
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .starts_with("not a database")
    );
}

/// A store whose folder the system refuses to make is refused as not made, with its path.
///
/// Scenario: a store whose file is to be in a folder that is not there, inside a folder that the system lets be read and searched and not written, is migrated.
///
/// Expected behavior:
/// - it is `not_made`, with the path of the store's file;
/// - no folder is made.
#[cfg(unix)]
#[test]
fn a_store_whose_folder_cannot_be_made_is_not_made() {
    use std::os::unix::fs::PermissionsExt;

    let closed = folder("store-not-made");
    let data = closed.join("kinegraph").join("store.db");
    let store = Store::Sqlite { data: data.clone() };
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o500)).unwrap();

    let migrated = versions(migrate(&store, &MOVES, PATIENT));

    fs::set_permissions(&closed, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(
        migrated,
        Err(StoreRefusal::Refused(StoreRefused::NotMade {
            path: data.display().to_string(),
        }))
    );
    assert!(!closed.join("kinegraph").exists());
}

/// A store whose version is below 0, which no move writes, is refused as no store, with its path, and left as it was.
///
/// Scenario: a store's file is made, its version set to -1, and it is migrated.
///
/// Expected behavior:
/// - it is `not_a_store`, with the file's path;
/// - its version is still -1, and it holds no table.
#[test]
fn a_store_below_version_0_is_refused_as_no_store() {
    let (path, store) = store("below-zero");
    moved(&path, 0)
        .execute_batch("PRAGMA user_version = -1")
        .unwrap();

    let migrated = versions(migrate(&store, &MOVES, PATIENT));

    assert_eq!(
        migrated,
        Err(StoreRefusal::Refused(StoreRefused::NotAStore {
            path: path.display().to_string(),
        }))
    );
    let connection = opened(&path);
    let kept: i64 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(kept, -1);
    assert_eq!(tables(&connection), Vec::<String>::new());
}

/// A store whose file the system lets be read and not written is refused as not admitted, with its path and no setting.
///
/// Scenario: a store's file is made, its mode set to be read alone, and it is migrated.
///
/// Expected behavior:
/// - it is `not_admitted`, with the file's path, and no setting.
#[cfg(unix)]
#[test]
fn a_store_that_cannot_be_written_is_not_admitted() {
    use std::os::unix::fs::PermissionsExt;

    let (path, store) = store("read-only");
    drop(moved(&path, 0));
    fs::set_permissions(&path, fs::Permissions::from_mode(0o400)).unwrap();

    let migrated = versions(migrate(&store, &MOVES, PATIENT));

    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(
        migrated,
        Err(StoreRefusal::Refused(StoreRefused::NotAdmitted {
            path: path.display().to_string(),
            setting: None,
        }))
    );
}

/// A store whose write lock another holds past the busy time is refused as in use, and left as it is.
///
/// Scenario: a store moved by the first move is held in a write by another connection, and migrated by the two with a busy time of 50 ms.
///
/// Expected behavior:
/// - it is `in_use`;
/// - once the other lets go, the store is still at 1.
#[test]
fn a_store_that_another_holds_is_in_use() {
    let (path, store) = store("held");
    let mut other = moved(&path, 1);
    let held = write(&mut other).unwrap();

    let migrated = versions(migrate(&store, &MOVES, HASTY));
    drop(held);

    assert_eq!(migrated, Err(StoreRefusal::Refused(StoreRefused::InUse)));
    assert_eq!(version(&other), Ok(1));
}

/// Two that migrate one missing store at once each leave it at the count of the moves, and make each move once.
///
/// Scenario: two threads migrate one store whose file is missing, at once, each with a busy time of 10 s.
///
/// Expected behavior:
/// - each leaves 2;
/// - exactly one found no version or 0, the one that made the first move, and the other found a version from 1 to 2;
/// - the store is at 2, with each table once.
#[test]
fn two_that_migrate_one_store_at_once_make_each_move_once() {
    let (path, store) = store("at-once");
    let store = Arc::new(store);

    let both: Vec<_> = (0..2)
        .map(|_| {
            let store = Arc::clone(&store);
            thread::spawn(move || versions(migrate(&store, &MOVES, PATIENT)))
        })
        .collect();
    let both: Vec<_> = both.into_iter().map(|each| each.join().unwrap()).collect();

    for each in &both {
        assert!(matches!(each, Ok((_, 2))), "{both:?}");
    }
    let first = (both.iter())
        .filter(|each| matches!(each, Ok((None | Some(0), _))))
        .count();
    let after = (both.iter())
        .filter(|each| matches!(each, Ok((Some(1..=2), _))))
        .count();
    assert_eq!((first, after), (1, 1), "{both:?}");
    let connection = opened(&path);
    assert_eq!(version(&connection), Ok(2));
    assert_eq!(tables(&connection), ["child", "parent", "unrelated"]);
}

/// A move whose statement SQLite fails is not made: the store is refused as not moved, with what SQLite said, and stays at the version before it.
///
/// Scenario: a store at version 0 already holds a table `parent`, which the first move makes; it is migrated by the two.
///
/// Expected behavior:
/// - it is `not_moved`, the build at 2 and the store at 0, with what SQLite said, which names `parent`;
/// - the store stays at 0, with `parent` alone.
#[test]
fn a_move_whose_statement_fails_is_not_moved_with_what_sqlite_said() {
    let (path, store) = store("table-there");
    moved(&path, 0)
        .execute_batch("CREATE TABLE parent (id INTEGER PRIMARY KEY) STRICT")
        .unwrap();

    let migrated = versions(migrate(&store, &MOVES, PATIENT));

    let said = match migrated {
        Err(StoreRefusal::Refused(StoreRefused::NotMoved {
            server_version: 2,
            store_version: 0,
            cause: MoveNotMade::Refused { said },
        })) => said,
        other => panic!("{other:?}"),
    };
    assert!(said.contains("parent"), "{said}");
    let connection = opened(&path);
    assert_eq!(version(&connection), Ok(0));
    assert_eq!(tables(&connection), ["parent"]);
}

/// A store that holds a row that references no row is not moved, with that row's table, and stays at the version before the move.
///
/// Scenario: a store moved by the first move holds a row of `child` that references no row of `parent`, written with its keys off; it is migrated by the two.
///
/// Expected behavior:
/// - it is `not_moved`, the build at 2 and the store at 1, with the table `child`;
/// - the store stays at 1, with no `unrelated`.
#[test]
fn a_store_that_holds_a_reference_to_no_row_is_not_moved_with_its_table() {
    let (path, store) = store("dangling");
    moved(&path, 1)
        .execute_batch(
            "PRAGMA foreign_keys = OFF; INSERT INTO child (id, parent) VALUES (1, 7); PRAGMA foreign_keys = ON",
        )
        .unwrap();

    let migrated = versions(migrate(&store, &MOVES, PATIENT));

    assert_eq!(
        migrated,
        Err(StoreRefusal::Refused(StoreRefused::NotMoved {
            server_version: 2,
            store_version: 1,
            cause: MoveNotMade::Dangling {
                table: "child".to_owned(),
            },
        }))
    );
    let connection = opened(&path);
    assert_eq!(version(&connection), Ok(1));
    assert_eq!(tables(&connection), ["child", "parent"]);
}
