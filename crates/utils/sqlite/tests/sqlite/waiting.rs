// SPDX-License-Identifier: Apache-2.0
//! An opening, and a reading of a file's version, waits for what another connection holds for the busy time that it is given, and no longer.

use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use kinegraph_sqlite::{Connection, Fault, open, version_in};

use crate::files::{HASTY, PATIENT, folder};

/// Returns a connection to a new database in the file `kept.db` of the test `name`'s own folder, in SQLite's rollback journal, as a tool other than this crate makes one, with a table to write in.
fn written_by_another(name: &str) -> (Connection, PathBuf) {
    let path = folder(name).join("kept.db");
    let other = Connection::open(&path).unwrap();
    other
        .execute_batch("CREATE TABLE kept (a INTEGER) STRICT")
        .unwrap();
    (other, path)
}

/// An opening of a file in the rollback journal whose write lock another connection holds waits for it, and then switches the file to the write-ahead log.
///
/// Scenario: a connection to a file in the rollback journal begins a transaction that takes the write lock and writes, and lets it go about 200 ms later, on another thread; meanwhile the file is opened with a busy time of 10 s.
///
/// Expected behavior:
/// - it is opened, in the write-ahead log.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the other connection lets go of its lock after a while, and no clock is handed to the test"
)]
fn an_opening_waits_for_a_write_lock_that_another_holds_and_lets_go() {
    let (other, path) = written_by_another("waits");
    other
        .execute_batch("BEGIN IMMEDIATE; INSERT INTO kept VALUES (1)")
        .unwrap();
    let letting_go = thread::spawn(move || {
        thread::sleep(Duration::from_millis(200));
        other.execute_batch("COMMIT").unwrap();
    });

    let opened = open(&path, PATIENT).map(|connection| {
        connection
            .query_row("PRAGMA journal_mode", [], |row| row.get::<_, String>(0))
            .unwrap()
    });

    letting_go.join().unwrap();
    assert_eq!(opened, Ok("wal".to_owned()));
}

/// A reading of the version of a file in the rollback journal that another connection holds whole waits for it to let go, for the busy time that it is given.
///
/// Scenario: a connection to a file in the rollback journal at version 3 begins an exclusive transaction and writes, and lets it go about 200 ms later, on another thread; meanwhile the file's version is read with a busy time of 10 s.
///
/// Expected behavior:
/// - it reads 3.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the other connection lets go of its lock after a while, and no clock is handed to the test"
)]
fn a_version_is_read_once_a_lock_that_another_holds_whole_is_let_go() {
    let (other, path) = written_by_another("version-waits");
    other
        .execute_batch("PRAGMA user_version = 3; BEGIN EXCLUSIVE; INSERT INTO kept VALUES (1)")
        .unwrap();
    let letting_go = thread::spawn(move || {
        thread::sleep(Duration::from_millis(200));
        other.execute_batch("COMMIT").unwrap();
    });

    let read = version_in(&path, PATIENT);

    letting_go.join().unwrap();
    assert_eq!(read, Ok(3));
}

/// A reading of the version of a file that another connection holds whole is busy once the busy time that it is given has passed, and well within a second.
///
/// Scenario: a connection to a file in the rollback journal begins an exclusive transaction and writes, and holds it; the file's version is read with a busy time of 50 ms.
///
/// Expected behavior:
/// - it is `Busy`, in less than a second.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "how long the reading waits is what the test holds, and no clock is handed to it"
)]
fn a_version_is_busy_after_its_busy_time_where_another_holds_the_file_whole() {
    let (other, path) = written_by_another("version-held-whole");
    other
        .execute_batch("BEGIN EXCLUSIVE; INSERT INTO kept VALUES (1)")
        .unwrap();

    let started = Instant::now();
    let read = version_in(&path, HASTY);
    let waited = started.elapsed();

    assert_eq!(read, Err(Fault::Busy));
    assert!(waited < Duration::from_secs(1), "{waited:?}");
}

/// An opening of a file that another connection holds whole is busy once its busy time has passed, and well within a second.
///
/// Scenario: a connection to a file in the rollback journal begins an exclusive transaction and writes, and holds it; the file is opened with a busy time of 50 ms.
///
/// Expected behavior:
/// - it is `Busy`, in less than a second.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "how long the opening waits is what the test holds, and no clock is handed to it"
)]
fn an_opening_of_a_file_held_whole_is_busy_after_its_busy_time() {
    let (other, path) = written_by_another("held-whole");
    other
        .execute_batch("BEGIN EXCLUSIVE; INSERT INTO kept VALUES (1)")
        .unwrap();

    let started = Instant::now();
    let opened = open(&path, HASTY).map(|_| ());
    let waited = started.elapsed();

    assert_eq!(opened, Err(Fault::Busy));
    assert!(waited < Duration::from_secs(1), "{waited:?}");
}
