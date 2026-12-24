// SPDX-License-Identifier: Apache-2.0
//! A database's version is the count of moves applied to it: each move is made whole, in order, once, and a version that no list of the moves given wrote is refused.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use kinegraph_sqlite::{Connection, Fault, Moved, forward, make, memory, open, version};

use crate::damaging::damaged_past_its_first_page;
use crate::files::{PATIENT, folder};
use crate::journals::tables;

/// The moves of these tests: each makes one table, so that a move made twice is refused.
const MOVES: [&str; 3] = [
    "CREATE TABLE one (a INTEGER) STRICT",
    "CREATE TABLE two (b INTEGER) STRICT",
    "CREATE TABLE three (c INTEGER) STRICT",
];

/// How many times a mover of `two_that_move_one_database_at_once_make_each_move_once` tries again for one lock, sleeping a millisecond between tries, before it is answered busy: about ten seconds, far more than the other's moves take with a slow disk's syncs, and few enough that a move that waits on what never comes fails the test rather than holding it.
const TRIES: i32 = 10_000;

/// Each move is made in order, and the version is then their count; a database at that count is left as it is.
///
/// Scenario: a new database is moved forward by the three moves, then again by the same three.
///
/// Expected behavior:
/// - the first finds 0 and leaves 3, and the version is 3, with the three tables;
/// - the second finds 3 and leaves 3, and changes nothing.
#[test]
fn each_move_is_made_in_order_and_the_version_is_their_count() {
    let mut kept = memory().unwrap();

    let first = forward(&mut kept, &MOVES);
    let second = forward(&mut kept, &MOVES);

    assert_eq!(first, Ok(Moved { found: 0, left: 3 }));
    assert_eq!(second, Ok(Moved { found: 3, left: 3 }));
    assert_eq!(version(&kept), Ok(3));
    assert_eq!(tables(&kept), ["one", "three", "two"]);
}

/// A database goes on from its version: only the moves past it are made.
///
/// Scenario: a new database is moved forward by the first move alone, then by all three.
///
/// Expected behavior:
/// - the first leaves 1;
/// - the second finds 1 and leaves 3, so the first move is not made again (it would fail).
#[test]
fn a_database_goes_on_from_its_version() {
    let mut kept = memory().unwrap();

    let first = forward(&mut kept, &MOVES[..1]);
    let all = forward(&mut kept, &MOVES);

    assert_eq!(first, Ok(Moved { found: 0, left: 1 }));
    assert_eq!(all, Ok(Moved { found: 1, left: 3 }));
}

/// A move that SQLite refuses is made not at all: it is unmoved at the version before it, the moves before it stay made, and the database is left at that version, with nothing of the move.
///
/// Scenario: a new database is moved forward by the first move, then by a second that makes a table `four` and then the table `one` again, which SQLite refuses.
///
/// Expected behavior:
/// - it is `Unmoved` at 1, with what SQLite said;
/// - the version is 1, and the tables are `one` alone: no `four`.
#[test]
fn a_move_that_sqlite_refuses_is_made_not_at_all() {
    let mut kept = memory().unwrap();
    let refused = [
        MOVES[0],
        "CREATE TABLE four (d INTEGER) STRICT; CREATE TABLE one (a INTEGER) STRICT",
    ];

    let moved = forward(&mut kept, &refused);

    assert!(
        matches!(moved, Err(Fault::Unmoved { at: 1, ref said }) if said.contains("one")),
        "{moved:?}"
    );
    assert_eq!(version(&kept), Ok(1));
    assert_eq!(tables(&kept), ["one"]);
}

/// A move that meets a damaged page is a file that is no database, as outside a move, and not a move that the database refused.
///
/// Scenario: a database in a file is moved by the first move, which makes the table `one`, and closed; its pages past its first are damaged; then it is opened and moved by a second move that reads `one`.
///
/// Expected behavior:
/// - the move is `NotADatabase`, and not `Unmoved`;
/// - the version stays 1.
#[test]
fn a_move_over_a_damaged_page_is_not_a_database() {
    let path = folder("moving-damaged").join("kept.db");
    {
        let mut kept = make(&path, PATIENT).unwrap();
        forward(&mut kept, &MOVES[..1]).unwrap();
    }
    damaged_past_its_first_page(&path);
    let mut kept = open(&path, PATIENT).unwrap();
    let reading = [MOVES[0], "CREATE TABLE copied AS SELECT a FROM one"];

    let moved = forward(&mut kept, &reading);

    assert_eq!(moved, Err(Fault::NotADatabase));
    assert_eq!(version(&kept), Ok(1));
}

/// A move that meets a full database is the failure that it meets, as outside a move, and not a move that the database refused: it is made not at all, and is made once there is room.
///
/// Scenario: a database moved by the first move is given a limit of pages a few past those that it holds, then a move that makes a table and writes into it far more than fits; then the limit is lifted, and the same moves are given again.
///
/// Expected behavior:
/// - the move is `Failed`, with what SQLite said of the full database, and not `Unmoved`;
/// - the version stays 1, and the tables are `one` alone;
/// - once the limit is lifted, the move is made, from 1 to 2.
#[test]
fn a_move_that_meets_a_full_database_is_failed_and_not_unmoved() {
    let mut kept = memory().unwrap();
    forward(&mut kept, &MOVES[..1]).unwrap();
    let pages: i64 = kept
        .pragma_query_value(None, "page_count", |row| row.get(0))
        .unwrap();
    kept.pragma_update(None, "max_page_count", pages + 4)
        .unwrap();
    let filling = [
        MOVES[0],
        "CREATE TABLE big (b BLOB) STRICT; INSERT INTO big VALUES (randomblob(1000000))",
    ];

    let full = forward(&mut kept, &filling);
    let (at_full, tables_at_full) = (version(&kept), tables(&kept));
    kept.pragma_update(None, "max_page_count", 1_073_741_823)
        .unwrap();
    let lifted = forward(&mut kept, &filling);

    assert!(
        matches!(full, Err(Fault::Failed { ref said }) if said.contains("full")),
        "{full:?}"
    );
    assert_eq!((at_full, tables_at_full), (Ok(1), vec!["one".to_owned()]));
    assert_eq!(lifted, Ok(Moved { found: 1, left: 2 }));
}

/// A move that SQLite refuses at its commit is a move that the database refused: it is unmoved at the version before it, with nothing of it made.
///
/// Scenario: a new database is given a commit hook that refuses every commit, then the first move, whose text is sound; the hook is then taken away.
///
/// Expected behavior:
/// - it is `Unmoved` at 0, with what SQLite said;
/// - the version stays 0, and the database has no table.
#[test]
fn a_move_that_sqlite_refuses_at_its_commit_is_unmoved() {
    let mut kept = memory().unwrap();
    kept.commit_hook(Some(|| true)).unwrap();

    let moved = forward(&mut kept, &MOVES[..1]);
    kept.commit_hook(None::<fn() -> bool>).unwrap();

    assert!(
        matches!(moved, Err(Fault::Unmoved { at: 0, ref said }) if !said.is_empty()),
        "{moved:?}"
    );
    assert_eq!(version(&kept), Ok(0));
    assert_eq!(tables(&kept), Vec::<String>::new());
}

/// A move that SQLite refuses for what it says or for what the database holds is unmoved at the version before it, whichever of SQLite's codes refuses it.
///
/// Scenario: on three new databases in memory, each moved by the first move, one more move is given: one that writes a row into `one` and then adds to it a column `NOT NULL` with no default, which SQLite refuses with its plain error (`SQLITE_ERROR`), as a code, since it names no place in the text; one that writes a text to `one`'s `rowid`, refused as a mismatch of types (`SQLITE_MISMATCH`); and one that makes a blob of two billion bytes, refused as too big (`SQLITE_TOOBIG`).
///
/// Expected behavior:
/// - each is `Unmoved` at 1, with what SQLite said;
/// - each database stays at version 1, and its table `one` holds no row.
#[test]
fn a_move_that_sqlite_refuses_for_what_it_says_or_holds_is_unmoved() {
    let refused = [
        "INSERT INTO one VALUES (1); ALTER TABLE one ADD COLUMN z INTEGER NOT NULL",
        "INSERT INTO one (rowid) VALUES ('x')",
        "SELECT zeroblob(2000000000)",
    ];

    for move_ in refused {
        let mut kept = memory().unwrap();
        let moved = forward(&mut kept, &[MOVES[0], move_]);
        let rows: i64 = kept
            .query_row("SELECT count(*) FROM one", [], |row| row.get(0))
            .unwrap();

        assert!(
            matches!(moved, Err(Fault::Unmoved { at: 1, ref said }) if !said.is_empty()),
            "{move_}: {moved:?}"
        );
        assert_eq!(version(&kept), Ok(1), "{move_}");
        assert_eq!(rows, 0, "{move_}");
    }
}

/// A database whose version is past the moves given, or below 0, is refused and left as it is.
///
/// Scenario: a database moved by two moves is moved forward by the first alone; another, whose version is set to -1, is moved forward and its version read.
///
/// Expected behavior:
/// - the first is `Newer`, with the version 2 found and 1 move given, and stays at 2 with its two tables;
/// - the second is `BelowZero` with -1, from `forward` and from `version`, and has no table.
#[test]
fn a_version_that_the_moves_did_not_write_is_refused() {
    let mut newer = memory().unwrap();
    forward(&mut newer, &MOVES[..2]).unwrap();
    let mut below = memory().unwrap();
    below.pragma_update(None, "user_version", -1).unwrap();

    let from_newer = forward(&mut newer, &MOVES[..1]);
    let from_below = forward(&mut below, &MOVES);

    assert_eq!(from_newer, Err(Fault::Newer { found: 2, moves: 1 }));
    assert_eq!(version(&newer), Ok(2));
    assert_eq!(tables(&newer), ["one", "two"]);
    assert_eq!(from_below, Err(Fault::BelowZero { found: -1 }));
    assert_eq!(version(&below), Err(Fault::BelowZero { found: -1 }));
    assert_eq!(tables(&below), Vec::<String>::new());
}

/// Two that move one database at once make each move once, and both leave it at the count of the moves.
///
/// Scenario: a database is made in a file; a third connection holds its write lock while two others, each on a thread of its own, move it forward by the three moves, each telling from its busy handler that it waits; once each waits or has ended, the third lets the lock go.
///
/// Expected behavior:
/// - both leave 3, and one of them found 0;
/// - the version is 3, with the three tables, each made once (a move made twice would fail).
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "a mover waits on the other's lock by sleeping between its tries, as SQLite's own busy time does"
)]
fn two_that_move_one_database_at_once_make_each_move_once() {
    let path = folder("moved-at-once").join("kept.db");
    drop(make(&path, PATIENT).unwrap());
    let gate = open(&path, PATIENT).unwrap();
    gate.execute_batch("BEGIN IMMEDIATE").unwrap();
    let waiting = [
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicBool::new(false)),
    ];

    let movers = waiting.clone().map(|waits| {
        let path = path.clone();
        thread::spawn(move || {
            let mut mover = open(&path, PATIENT).unwrap();
            mover
                .busy_handler(Some(move |tries| {
                    waits.store(true, Ordering::SeqCst);
                    thread::sleep(Duration::from_millis(1));
                    tries < TRIES
                }))
                .unwrap();
            forward(&mut mover, &MOVES)
        })
    });
    while !movers
        .iter()
        .zip(&waiting)
        .all(|(mover, waits)| waits.load(Ordering::SeqCst) || mover.is_finished())
    {
        thread::yield_now();
    }
    gate.execute_batch("COMMIT").unwrap();
    let moved = movers.map(|mover| mover.join().unwrap().unwrap());

    assert!(moved.iter().all(|moved| moved.left == 3), "{moved:?}");
    assert!(moved.iter().any(|moved| moved.found == 0), "{moved:?}");
    assert_eq!(version(&gate), Ok(3));
    assert_eq!(tables(&gate), ["one", "three", "two"]);
}

/// The first move of the tests of references: a table `parent`, and a table `child` whose rows reference it and are deleted with it, each with one row.
const REFERENCED: &str = "
    CREATE TABLE parent (id INTEGER PRIMARY KEY) STRICT;
    CREATE TABLE child (
        id INTEGER PRIMARY KEY,
        parent INTEGER NOT NULL REFERENCES parent (id) ON DELETE CASCADE
    ) STRICT;
    INSERT INTO parent VALUES (1);
    INSERT INTO child VALUES (1, 1);
";

/// Returns how many rows the table `table` holds, and whether the connection's `foreign_keys` is on.
#[cfg(test)]
fn rows_and_keys(connection: &Connection, table: &str) -> (i64, bool) {
    let rows = connection
        .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
            row.get(0)
        })
        .unwrap();
    let keys: i64 = connection
        .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
        .unwrap();
    (rows, keys == 1)
}

/// A move rebuilds a table that another references, as SQLite's page on changing a table does it, and every row is kept.
///
/// Scenario: a database in memory is moved by `REFERENCED`, and then by a move that makes a new `parent` with another column, copies the rows into it, drops the old and renames the new.
///
/// Expected behavior:
/// - it is moved from 0 to 2;
/// - `child` still holds its row, and `parent` its row;
/// - `foreign_keys` is on again.
#[test]
fn a_move_rebuilds_a_table_that_another_references_and_every_row_is_kept() {
    let mut kept = memory().unwrap();
    let rebuilt = "
        CREATE TABLE parent_new (id INTEGER PRIMARY KEY, name TEXT) STRICT;
        INSERT INTO parent_new (id) SELECT id FROM parent;
        DROP TABLE parent;
        ALTER TABLE parent_new RENAME TO parent;
    ";

    let moved = forward(&mut kept, &[REFERENCED, rebuilt]);

    assert_eq!(moved, Ok(Moved { found: 0, left: 2 }));
    assert_eq!(rows_and_keys(&kept, "child"), (1, true));
    assert_eq!(rows_and_keys(&kept, "parent"), (1, true));
}

/// A move that leaves a row whose reference names no row is refused, and rolled back.
///
/// Scenario: a database in memory is moved by `REFERENCED`, and then by a move that deletes the row of `parent` that `child`'s row references.
///
/// Expected behavior:
/// - it is `Dangling` at 1, naming `child`;
/// - the version stays 1, and `parent` still holds its row;
/// - `foreign_keys` is on again.
#[test]
fn a_move_that_leaves_a_reference_to_no_row_is_refused() {
    let mut kept = memory().unwrap();
    forward(&mut kept, &[REFERENCED]).unwrap();

    let moved = forward(&mut kept, &[REFERENCED, "DELETE FROM parent"]);

    assert_eq!(
        moved,
        Err(Fault::Dangling {
            at: 1,
            table: "child".to_owned(),
        })
    );
    assert_eq!(version(&kept), Ok(1));
    assert_eq!(rows_and_keys(&kept, "parent"), (1, true));
}

/// A move whose text begins or ends a transaction is refused whole, and leaves the connection's own transactions free.
///
/// Scenario: on two databases in memory, a move is given that makes a table, commits, begins again and makes another; and one that makes a table and rolls back. Then a third database is moved by a move that makes a table inside a savepoint, and its connection begins and commits a transaction of its own.
///
/// Expected behavior:
/// - the first two are `Unmoved` at 0, and stay at version 0, with no table made;
/// - the third is moved to 1, with its table, and its own transaction is committed.
#[test]
fn a_move_that_begins_or_ends_a_transaction_is_made_not_at_all() {
    let texts = [
        "CREATE TABLE a (x INTEGER) STRICT; COMMIT; BEGIN; CREATE TABLE b (x INTEGER) STRICT",
        "CREATE TABLE a (x INTEGER) STRICT; ROLLBACK",
    ];
    let refused = texts.map(|text| {
        let mut kept = memory().unwrap();
        let moved = forward(&mut kept, &[text])
            .map_err(|fault| matches!(fault, Fault::Unmoved { at: 0, said: _ }));
        (moved, version(&kept), tables(&kept))
    });
    let mut saved = memory().unwrap();
    let moved = forward(
        &mut saved,
        &["SAVEPOINT s; CREATE TABLE a (x INTEGER) STRICT; RELEASE s"],
    );
    let own = saved.execute_batch("BEGIN; CREATE TABLE b (x INTEGER) STRICT; COMMIT");

    for answer in refused {
        assert_eq!(answer, (Err(true), Ok(0), Vec::<String>::new()));
    }
    assert_eq!(moved, Ok(Moved { found: 0, left: 1 }));
    assert_eq!(own, Ok(()));
    assert_eq!(tables(&saved), ["a", "b"]);
}

/// A database that already holds a row that references no row is moved no further until the row is mended.
///
/// Scenario: a database in memory is moved by `REFERENCED`; its connection, with its keys turned off, deletes `parent`'s row, and turns them on again; it is then moved by one more move, which makes an unrelated table; then `child`'s row is deleted, and the move is asked again.
///
/// Expected behavior:
/// - the first ask is `Dangling` at 1, naming `child`, and the version stays 1, with no new table;
/// - once the row is mended, the move is made, from 1 to 2.
#[test]
fn a_database_that_holds_a_reference_to_no_row_is_moved_no_further_until_it_is_mended() {
    let mut kept = memory().unwrap();
    forward(&mut kept, &[REFERENCED]).unwrap();
    kept.execute_batch("PRAGMA foreign_keys = OFF; DELETE FROM parent; PRAGMA foreign_keys = ON")
        .unwrap();
    let moves = [REFERENCED, "CREATE TABLE unrelated (x INTEGER) STRICT"];

    let refused = forward(&mut kept, &moves);
    let held = (version(&kept), tables(&kept));
    kept.execute_batch("DELETE FROM child").unwrap();
    let mended = forward(&mut kept, &moves);

    assert_eq!(
        refused,
        Err(Fault::Dangling {
            at: 1,
            table: "child".to_owned(),
        })
    );
    assert_eq!(held, (Ok(1), vec!["child".to_owned(), "parent".to_owned()]));
    assert_eq!(mended, Ok(Moved { found: 1, left: 2 }));
}
