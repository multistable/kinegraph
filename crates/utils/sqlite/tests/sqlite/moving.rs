// SPDX-License-Identifier: Apache-2.0
//! A database's version is the count of moves applied to it: each move is made whole, in order, once, and a version that no list of the moves given wrote is refused.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use kinegraph_sqlite::{Connection, Fault, Moved, forward, make, memory, open, version};

use crate::files::{PATIENT, folder};

/// The moves of these tests: each makes one table, so that a move made twice fails.
const MOVES: [&str; 3] = [
    "CREATE TABLE one (a INTEGER) STRICT",
    "CREATE TABLE two (b INTEGER) STRICT",
    "CREATE TABLE three (c INTEGER) STRICT",
];

/// How many times a mover of `two_that_move_one_database_at_once_make_each_move_once` tries again for one lock, yielding its thread between tries, before it is answered busy: far more than one move of the other takes, and few enough that a move that waits on what never comes fails the test rather than holding it.
const TRIES: i32 = 1_000_000;

/// Returns the names of the tables of the database that `connection` reaches, in the order of their names.
#[cfg(test)]
fn tables(connection: &Connection) -> Vec<String> {
    let mut statement = connection
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY name")
        .unwrap();
    statement
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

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

/// A move that SQLite refuses is made not at all: the database is left at the version before it, with nothing of the move.
///
/// Scenario: a new database is moved forward by the first move, then by a second that makes a table `four` and then the table `one` again, which SQLite refuses.
///
/// Expected behavior:
/// - it is `Failed`;
/// - the version is 1, and the tables are `one` alone: no `four`.
#[test]
fn a_move_that_fails_is_made_not_at_all() {
    let mut kept = memory().unwrap();
    let failing = [
        MOVES[0],
        "CREATE TABLE four (d INTEGER) STRICT; CREATE TABLE one (a INTEGER) STRICT",
    ];

    let moved = forward(&mut kept, &failing);

    assert!(matches!(moved, Err(Fault::Failed { said: _ })), "{moved:?}");
    assert_eq!(version(&kept), Ok(1));
    assert_eq!(tables(&kept), ["one"]);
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
                    thread::yield_now();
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
