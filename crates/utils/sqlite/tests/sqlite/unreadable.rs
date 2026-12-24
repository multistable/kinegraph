// SPDX-License-Identifier: Apache-2.0
//! Which of SQLite's errors say that what a database holds cannot be read back as it was kept, met on databases that hold such a thing, and one that does not.

use std::fs;

use kinegraph_sqlite::{Connection, Error, make, memory, unreadable};

use crate::files::{PATIENT, folder};

/// Returns a database in memory with a table `kept` of one column of no type, holding the text that is not UTF-8 and the number 1.
#[cfg(test)]
fn held() -> Connection {
    let connection = memory().unwrap();
    connection
        .execute_batch(
            "CREATE TABLE kept (value, PRIMARY KEY (value));
             INSERT INTO kept VALUES (CAST(x'ff' AS TEXT)), (1);",
        )
        .unwrap();
    connection
}

/// Returns the error of reading `statement`'s first column of its first row as a text, on `connection`.
#[cfg(test)]
fn read_as_text(connection: &Connection, statement: &str) -> Error {
    connection
        .query_row(statement, [], |row| row.get::<_, String>(0))
        .unwrap_err()
}

/// SQLite's errors that say that what a database holds cannot be read back as it was kept are judged unreadable, and one that SQLite answers otherwise is not.
///
/// Scenario: on a table of one column of no type, which holds a text that is not UTF-8 and a number, the text and the number are each read as a text; a table that is not there, and a column that is not there, are read; a second row of one key is written; a file whose pages past the first are damaged, and a file whose header is emptied, are each read.
///
/// Expected behavior:
/// - the text that is not UTF-8, the number read as a text, the table and the column that are not there, the damaged page and the file that is no database are judged unreadable;
/// - the second row of one key, which SQLite refuses as a broken constraint, is not.
#[test]
fn what_cannot_be_read_back_as_it_was_kept_is_unreadable_and_a_broken_key_is_not() {
    let connection = held();
    let not_utf8 = read_as_text(
        &connection,
        "SELECT value FROM kept WHERE typeof(value) = 'text'",
    );
    let number = read_as_text(&connection, "SELECT value FROM kept WHERE value = 1");
    let no_table = read_as_text(&connection, "SELECT value FROM gone");
    let no_column = read_as_text(&connection, "SELECT gone FROM kept");
    let twice = connection
        .execute("INSERT INTO kept VALUES (1)", [])
        .unwrap_err();

    assert_eq!(
        [
            &not_utf8,
            &number,
            &no_table,
            &no_column,
            &damaged(),
            &no_database()
        ]
        .map(unreadable),
        [true; 6],
        "{not_utf8:?} {number:?} {no_table:?} {no_column:?}"
    );
    assert!(!unreadable(&twice), "{twice:?}");
}

/// Returns the error of reading a database whose pages past its first are overwritten with `0xff`, with no write-ahead log left.
#[cfg(test)]
fn damaged() -> Error {
    let path = folder("unreadable-damaged").join("kept.db");
    {
        let connection = make(&path, PATIENT).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE kept (value TEXT);
                 WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 200)
                 INSERT INTO kept SELECT printf('%0100d', i) FROM n;",
            )
            .unwrap();
    }
    assert!(!path.with_extension("db-wal").exists());
    let mut file = fs::read(&path).unwrap();
    assert!(file.len() > 4096, "{} bytes", file.len());
    for byte in file.iter_mut().skip(4096) {
        *byte = 0xff;
    }
    fs::write(&path, file).unwrap();
    read_as_text(&Connection::open(&path).unwrap(), "SELECT value FROM kept")
}

/// Returns the error of reading a file whose first 100 bytes, a database's header, are 0.
#[cfg(test)]
fn no_database() -> Error {
    let path = folder("unreadable-no-database").join("kept.db");
    fs::write(&path, vec![0_u8; 8192]).unwrap();
    read_as_text(&Connection::open(&path).unwrap(), "SELECT value FROM kept")
}
