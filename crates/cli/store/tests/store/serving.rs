// SPDX-License-Identifier: Apache-2.0
//! The store that a server serves as it starts, by the table of versions §3, row by row, in each mode, over a build of two moves or fewer; a further connection to it, which reaches the same database, in a file or in memory; and the refusal of what a host meets on it, with its own path.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use kinegraph_store::{Opened, StoreRefusal, migrate, served};
use output::StoreRefused;
use settings::{Mode, Store};
use sqlite::{Connection, Fault, forward, make, open, version};

use crate::journals::{hot, journaled, listing, tables};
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

/// Returns the versions that a store was found and left at, or its refusal.
fn versions(opened: Result<Opened, StoreRefusal>) -> Result<(Option<u32>, u32), StoreRefusal> {
    opened.map(|opened| (opened.found, opened.left))
}

/// Returns the version of the file at `path`, which is there.
fn at(path: &Path) -> u32 {
    version(&open(path, PATIENT).unwrap()).unwrap()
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

        let at_own = versions(served(&own_store, &MOVES[..1], mode, PATIENT, |_| Ok(None)));
        let at_next = versions(served(&next_store, &MOVES[..1], mode, PATIENT, |_| {
            Ok(None)
        }));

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

    let made = served(&missing_store, &MOVES, Mode::Development, PATIENT, |_| {
        Ok(None)
    })
    .unwrap();
    let moved_on = versions(served(
        &older_store,
        &MOVES,
        Mode::Development,
        PATIENT,
        |_| Ok(None),
    ));

    assert_eq!((made.found, made.left), (None, 2));
    assert_eq!(tables(&made.connection).len(), 2);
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

    let not_there = versions(served(
        &missing_store,
        &MOVES,
        Mode::Production,
        PATIENT,
        |_| Ok(None),
    ));
    let behind = versions(served(
        &older_store,
        &MOVES,
        Mode::Production,
        PATIENT,
        |_| Ok(None),
    ));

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

        let refused = versions(served(&store, &[], mode, PATIENT, |_| Ok(None)));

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
    let opened = served(&Store::Memory, &MOVES, Mode::Development, PATIENT, |_| {
        Ok(None)
    })
    .unwrap();

    assert_eq!((opened.found, opened.left), (None, 2));
    assert_eq!(tables(&opened.connection).len(), 2);
}

/// Returns the numbers that the table `first` of the store that `connection` reaches holds, in their order.
fn firsts(connection: &Connection) -> Vec<i64> {
    let mut read = connection
        .prepare("SELECT x FROM first ORDER BY x")
        .unwrap();
    (read.query_map([], |row| row.get(0)).unwrap())
        .collect::<Result<_, _>>()
        .unwrap()
}

/// The busy time with which these tests serve a store, which no other test gives.
const BUSY: Duration = Duration::from_millis(1_234);

/// Returns the settings that `connection` holds, as SQLite reads them back: its busy time in milliseconds, its journal, its `synchronous` and whether it holds its foreign keys.
fn settings_of(connection: &Connection) -> (i64, String, i64, i64) {
    let read = |name: &str| format!("PRAGMA {name}");
    let number =
        |name: &str| -> i64 { (connection.query_row(&read(name), [], |row| row.get(0))).unwrap() };
    let journal: String =
        (connection.query_row(&read("journal_mode"), [], |row| row.get(0))).unwrap();
    (
        number("busy_timeout"),
        journal,
        number("synchronous"),
        number("foreign_keys"),
    )
}

/// A further connection to a store in memory reaches the one database that the first reaches, each reading what the other wrote, and waits for a lock the busy time that the store was served with.
///
/// Scenario: a build of the two moves serves, in development, a `memory` store with a busy time of 1,234 ms, and a further connection is opened to it; the first writes 1 in the table `first`, and the further one writes 2.
///
/// Expected behavior:
/// - the further connection reaches the two tables, and reads its busy time back as 1,234 ms;
/// - each reads 1 and 2 in `first`.
#[test]
fn a_further_connection_to_a_store_in_memory_reaches_the_same_database() {
    let opened = served(&Store::Memory, &MOVES, Mode::Development, BUSY, |_| {
        Ok(None)
    })
    .unwrap();
    let further = opened.further().unwrap();
    opened
        .connection
        .execute("INSERT INTO first VALUES (1)", [])
        .unwrap();
    further.execute("INSERT INTO first VALUES (2)", []).unwrap();

    assert_eq!(tables(&further).len(), 2);
    assert_eq!(settings_of(&further).0, 1_234);
    assert_eq!(firsts(&opened.connection), [1, 2]);
    assert_eq!(firsts(&further), [1, 2]);
}

/// Two stores in memory of one process are two databases, as two servers' or two tests' are.
///
/// Scenario: a build of the two moves serves, in development, two `memory` stores; the first is written 1 in its table `first`.
///
/// Expected behavior:
/// - the second's `first`, and a further connection's to it, hold nothing.
#[test]
fn two_stores_in_memory_are_two_databases() {
    let one = served(&Store::Memory, &MOVES, Mode::Development, PATIENT, |_| {
        Ok(None)
    })
    .unwrap();
    let other = served(&Store::Memory, &MOVES, Mode::Development, PATIENT, |_| {
        Ok(None)
    })
    .unwrap();
    one.connection
        .execute("INSERT INTO first VALUES (1)", [])
        .unwrap();

    assert_eq!(firsts(&other.connection), Vec::<i64>::new());
    assert_eq!(firsts(&other.further().unwrap()), Vec::<i64>::new());
}

/// A further connection to a `sqlite` store reads what the first wrote, in either mode, and holds the first's settings and the busy time that the store was served with.
///
/// Scenario: a store made and moved by the two moves is served in each mode with a busy time of 1,234 ms, and a further connection is opened to it; the first writes 1 in the table `first`.
///
/// Expected behavior:
/// - the further connection reads 1 in `first`;
/// - it reads back a busy time of 1,234 ms, and the journal, `synchronous` and foreign keys that the first reads back.
#[test]
fn a_further_connection_to_a_file_s_store_reads_what_the_first_wrote() {
    for mode in MODES {
        let (path, store) = store(&format!("further-{mode:?}"));
        moved(&path, 2);
        let opened = served(&store, &MOVES, mode, BUSY, |_| Ok(None)).unwrap();
        let further = opened.further().unwrap();
        opened
            .connection
            .execute("INSERT INTO first VALUES (1)", [])
            .unwrap();

        assert_eq!(firsts(&further), [1], "{mode:?}");
        assert_eq!(settings_of(&further).0, 1_234, "{mode:?}");
        assert_eq!(
            settings_of(&further),
            settings_of(&opened.connection),
            "{mode:?}"
        );
    }
}

/// What a host meets on a store that it took is refused with the store's own path: the file of a `sqlite` store, and SQLite's name of a database in memory for a `memory` store, of the build whose moves served it.
///
/// Scenario: a `sqlite` store and a `memory` store are each served in development by the two moves, and each is asked the refusal of a damaged page, of a lock held past the busy time, and of a version past the moves, 9.
///
/// Expected behavior:
/// - the `sqlite` store's damaged page is `not_a_store` with its file's path, and the `memory` store's with `:memory:`;
/// - each lock is `in_use`;
/// - each version is `version`, the build at 2 and the store at 9.
#[test]
fn what_a_host_meets_on_a_store_that_it_took_is_refused_with_its_own_path() {
    let (path, store) = store("refused-own");
    let file = served(&store, &MOVES, Mode::Development, PATIENT, |_| Ok(None)).unwrap();
    let memory = served(&Store::Memory, &MOVES, Mode::Development, PATIENT, |_| {
        Ok(None)
    })
    .unwrap();

    let faults = || {
        [
            Fault::NotADatabase,
            Fault::Busy,
            Fault::Newer { found: 9, moves: 2 },
        ]
    };
    let refused = [&file, &memory].map(|opened| faults().map(|fault| opened.refusal(fault)));

    let not_a_store = |path: String| StoreRefusal::Refused(StoreRefused::NotAStore { path });
    let in_use = StoreRefusal::Refused(StoreRefused::InUse);
    let newer = unserved(2, Some(9));
    assert_eq!(
        refused,
        [
            [
                not_a_store(path.display().to_string()),
                in_use.clone(),
                newer.clone()
            ],
            [not_a_store(":memory:".to_owned()), in_use, newer],
        ]
    );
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

    let refused = versions(served(&store, &MOVES, Mode::Development, PATIENT, |_| {
        Ok(None)
    }));

    assert_eq!(
        refused,
        Err(StoreRefusal::Refused(StoreRefused::NotAdmitted {
            path: String::new(),
            setting: Some("journal_mode"),
        }))
    );
}

/// A store that a server refuses stays in the journal that it was in, and its folder holds what it held: its version is read through a connection that is given its busy time alone, and a file that the system does not let be written is refused as such before its version is judged.
///
/// Scenario: a server in production is started over an empty file, which SQLite reads as a database at version 0, then over a file in the rollback journal at version 0, then over a file in the write-ahead log at version 0 that its last connection closed, then over a file in the rollback journal at version 0 that no one may write; a server in development over a file in the rollback journal at version 5, newer than the next.
///
/// Expected behavior:
/// - each is `version`, with the store's version: 0, 0, 0, then 5; the file that no one may write is `not_admitted`, with its path, cut as a line carries it, and no setting;
/// - each store's folder holds the same files after as before, each with the same bytes: no journal is changed, and no log is left beside the file in the write-ahead log.
#[cfg(unix)]
#[test]
fn a_store_that_a_server_refuses_is_left_as_it_was() {
    use std::os::unix::fs::PermissionsExt;

    let (empty, empty_store) = store("refused-empty");
    fs::create_dir_all(empty.parent().unwrap()).unwrap();
    fs::write(&empty, b"").unwrap();
    let (older, older_store) = store("refused-older");
    journaled(&older, 0);
    let (logged, logged_store) = store("refused-logged");
    moved(&logged, 0);
    let (closed, closed_store) = store("refused-closed");
    journaled(&closed, 0);
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o444)).unwrap();
    let (newer, newer_store) = store("refused-newer");
    journaled(&newer, 5);
    let files = [&empty, &older, &logged, &closed, &newer];
    let before = files.map(|path| listing(path.parent().unwrap()));

    let refused = [
        (&empty_store, Mode::Production),
        (&older_store, Mode::Production),
        (&logged_store, Mode::Production),
        (&closed_store, Mode::Production),
        (&newer_store, Mode::Development),
    ]
    .map(|(store, mode)| versions(served(store, &MOVES, mode, PATIENT, |_| Ok(None))));

    let after = files.map(|path| listing(path.parent().unwrap()));
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o644)).unwrap();
    let unserved = |store_version| {
        Err(StoreRefusal::Refused(StoreRefused::Version {
            server_version: 2,
            store_version: Some(store_version),
        }))
    };
    let not_admitted = Err(StoreRefusal::Refused(StoreRefused::NotAdmitted {
        path: cli_runtime::cut(&closed.display().to_string()),
        setting: None,
    }));
    assert_eq!(
        refused,
        [
            unserved(0),
            unserved(0),
            unserved(0),
            not_admitted,
            unserved(5)
        ]
    );
    assert_eq!(after, before);
}

/// A store whose writer stopped inside a transaction is rolled back as its version is first read, as any opening of it does, and then served or moved by that version.
///
/// Scenario: each of three stores in the rollback journal holds pages that a transaction wrote, which wrote the version 7, and the journal that the writer left beside it; a server in production is started over one at version 2, a server in development over one at version 0, and `migrate` is run over one at version 0.
///
/// Expected behavior:
/// - the server in production serves its store at 2, found at 2;
/// - the server in development and `migrate` each move theirs from 0 to 2;
/// - no journal is left beside any of the three.
#[test]
fn a_store_whose_writer_stopped_inside_a_transaction_is_judged_by_its_version() {
    let (production, production_store) = store("hot-production");
    hot(&production, 2);
    let (development, development_store) = store("hot-development");
    hot(&development, 0);
    let (migrated, migrated_store) = store("hot-migrated");
    hot(&migrated, 0);

    let started = [
        versions(served(
            &production_store,
            &MOVES,
            Mode::Production,
            PATIENT,
            |_| Ok(None),
        )),
        versions(served(
            &development_store,
            &MOVES,
            Mode::Development,
            PATIENT,
            |_| Ok(None),
        )),
        versions(migrate(&migrated_store, &MOVES, PATIENT)),
    ];

    assert_eq!(
        started,
        [Ok((Some(2), 2)), Ok((Some(0), 2)), Ok((Some(0), 2))]
    );
    let journals = [&production, &development, &migrated]
        .map(|path| PathBuf::from(format!("{}-journal", path.display())).exists());
    assert_eq!(journals, [false; 3]);
}
