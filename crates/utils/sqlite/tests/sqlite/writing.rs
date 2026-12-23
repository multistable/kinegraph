// SPDX-License-Identifier: Apache-2.0
//! The two transactions: a write takes the write lock at its start, and a read reads one state of the database throughout.

use kinegraph_sqlite::{Connection, ErrorCode, make, open, read, write};

use crate::files::{HASTY, PATIENT, folder};

/// Returns how many rows the table `kept` holds.
#[cfg(test)]
fn count(connection: &Connection) -> i64 {
    connection
        .query_row("SELECT count(*) FROM kept", [], |row| row.get(0))
        .unwrap()
}

/// A write holds the write lock from its start, before it reads or writes anything, so no other write begins meanwhile.
///
/// Scenario: a write begins on one connection and does nothing; a second connection, whose busy time is 50 ms, begins a write.
///
/// Expected behavior:
/// - the second is refused as `DatabaseBusy`.
#[test]
fn a_write_holds_the_write_lock_from_its_start() {
    let path = folder("write").join("kept.db");
    let mut first = make(&path, PATIENT).unwrap();
    let mut second = open(&path, HASTY).unwrap();

    let held = write(&mut first).unwrap();
    let refused = write(&mut second).map(|_| ());

    assert_eq!(
        refused.map_err(|error| error.sqlite_error_code()),
        Err(Some(ErrorCode::DatabaseBusy))
    );
    drop(held);
}

/// A read reads one state of the database throughout, while another connection writes and commits.
///
/// Scenario: a table holds no row; a read counts its rows; another connection adds a row and commits; the read counts again.
///
/// Expected behavior:
/// - both counts are 0;
/// - the other connection finds 1 row.
#[test]
fn a_read_reads_one_state_throughout() {
    let path = folder("read").join("kept.db");
    let mut reader = make(&path, PATIENT).unwrap();
    reader
        .execute_batch("CREATE TABLE kept (a INTEGER) STRICT")
        .unwrap();
    let writer = open(&path, PATIENT).unwrap();

    let state = read(&mut reader).unwrap();
    let before = count(&state);
    writer
        .execute("INSERT INTO kept (a) VALUES (1)", [])
        .unwrap();
    let after = count(&state);

    assert_eq!((before, after), (0, 0));
    assert_eq!(count(&writer), 1);
}
