// SPDX-License-Identifier: Apache-2.0
//! runs' tables: each is named for runs, and each refuses what its types, checks and keys do not admit, and nothing more; and, in `runner`, the table of the store's runner, as its move makes it and a server writes it, and in `runner_read`, as a server reads it before it opens the store with its settings.

use at_once::at_once;
use kept_runs::{Keep, KeptRuns};
use runs::RunId;
use sqlite::{Connection, ErrorCode, memory};

use crate::files::{MOVES, in_memory};
use crate::made::{key, orders, shop, start};

mod runner;
mod runner_read;

/// An instant as a statement compares it, with nine digits of a fraction.
const COMPARED: &str = "2026-12-23T12:00:00.000000000Z";

/// The two columns that hold NULL: an attempt's instant of its hand-out, before it is handed out, and its text, once its run has ended.
const NULLABLE: [(&str, &str); 2] = [
    ("runs_attempts", "handed_out_at"),
    ("runs_attempts", "attempt"),
];

/// A digest of deployments §1's form.
const DIGEST: &str = "sha256:0707070707070707070707070707070707070707070707070707070707070707";

/// Returns a database in memory in which runs' two moves alone were made, so its version stays 0.
fn made() -> Connection {
    let connection = memory().unwrap();
    for made in MOVES {
        connection.execute_batch(made).unwrap();
    }
    connection
}

/// Every table and index that runs' two moves make is named for runs, and belongs to a table of runs.
///
/// Scenario: runs' two moves are made in a new database, and the name of each table and index that the database holds is read from `sqlite_schema` with the table that it belongs to, SQLite's own indexes among them.
///
/// Expected behavior:
/// - each name starts `runs_`, or, of an index that SQLite makes for a key, `sqlite_autoindex_runs_`;
/// - each belongs to a table whose name starts `runs_`, and there are the nine tables.
#[test]
fn every_name_that_runs_moves_make_is_runs_own() {
    let connection = made();
    let mut statement = connection
        .prepare("SELECT name, tbl_name, type FROM sqlite_schema ORDER BY name")
        .unwrap();
    let names: Vec<(String, String, String)> = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();

    let own = |name: &str| name.starts_with("runs_") || name.starts_with("sqlite_autoindex_runs_");
    let foreign: Vec<_> = (names.iter())
        .filter(|(name, table, _)| !own(name) || !table.starts_with("runs_"))
        .collect();
    let tables = names.iter().filter(|(_, _, kind)| kind == "table").count();
    assert_eq!((foreign, tables), (Vec::new(), 9));
}

/// Each table refuses what the crate's head lists, a record's number or a part's `changed` outside 1 to 2⁶³ − 1 among it, and admits a key that begins with U+0000, and a NULL in the two columns that hold one.
///
/// Scenario: in a database with runs' tables and the run `a` kept, a row is written for each: a run numbered 0, one numbered 2⁶³, one whose number is a text, one marked ended 2; a run whose digest is not written as deployments §1 writes one, by its hash's name, its length, its digits, and a NUL after its 64 digits; an empty key; a key, a `started`, a part, an occurrence, a progress, an attempt and a timer of the run `b`, which is not kept; a part changed at 0, and one changed at 2⁶³; an occurrence numbered 1; a progress that took less than none, that gave none, and that took more than it gave; an attempt marked ended 2; an attempt's first limit that is none of `wait`, `lost` and `deadline`, by a word of its own, a word in capitals and a blob; an attempt's ready instant, its first limit's instant and a timer's instant, as the format writes it and not as a statement compares it, of 30 characters with one of two bytes, of 30 bytes with one character of two, and of 30 bytes before a NUL and text after it; a store's runner keyed 2, and one whose word is a blob; and a blob in a text column of each table. A key that begins with U+0000 is written too, which is no empty key. Then, for each table, in a database with one row in each table, the table's row is written again; and, once it is taken out of the table, written with a NULL in each of its columns in turn, as the database reports the columns of each table.
///
/// Expected behavior:
/// - each is refused as a broken constraint, but for the key that begins with U+0000, which is kept, and for a NULL in an attempt's `handed_out_at` or its `attempt`, which is kept.
#[test]
fn each_table_refuses_what_its_types_checks_and_keys_do_not_admit() {
    let connection = seeded();
    let rows = not_admitted();

    assert_eq!(
        connection
            .execute_batch("INSERT INTO runs_keys VALUES ('shop', 'orders', char(0) || 'k', 'a')")
            .map_err(|error| error.sqlite_error_code()),
        Ok(())
    );
    for row in rows {
        let refused = connection.execute_batch(&row).err();
        assert_eq!(
            refused.as_ref().and_then(sqlite::Error::sqlite_error_code),
            Some(ErrorCode::ConstraintViolation),
            "{row}"
        );
    }

    for table in names(
        &made(),
        "SELECT name FROM sqlite_schema WHERE type = ?1",
        "table",
    ) {
        let seeded = seeded();
        refused(
            &seeded,
            &table,
            &format!("INSERT INTO {table} SELECT * FROM {table}"),
        );
        let columns = names(&seeded, "SELECT name FROM pragma_table_info(?1)", &table);
        assert!(!columns.is_empty(), "{table}");
        seeded
            .execute_batch(&format!(
                "PRAGMA foreign_keys = OFF; CREATE TEMP TABLE kept AS SELECT * FROM {table};
                 DELETE FROM {table}; PRAGMA foreign_keys = ON;"
            ))
            .unwrap();
        for column in &columns {
            if NULLABLE.contains(&(table.as_str(), column.as_str())) {
                continue;
            }
            let values: Vec<&str> = (columns.iter())
                .map(|other| if other == column { "NULL" } else { other })
                .collect();
            let row = format!(
                "INSERT INTO {table} ({}) SELECT {} FROM kept",
                columns.join(", "),
                values.join(", ")
            );
            refused(&seeded, &table, &row);
        }
    }
}

/// Returns a row, or a change of the row of `seeded`, for each thing that the tables do not admit, as the test of their refusals lists them.
fn not_admitted() -> Vec<String> {
    vec![
        format!("INSERT INTO runs_records VALUES ('shop', 'b', '{DIGEST}', 0, 0)"),
        format!("INSERT INTO runs_records VALUES ('shop', 'b', '{DIGEST}', 9223372036854775808, 0)"),
        format!("INSERT INTO runs_records VALUES ('shop', 'b', '{DIGEST}', 'one', 0)"),
        format!("INSERT INTO runs_records VALUES ('shop', 'b', '{DIGEST}', 1, 2)"),
        format!(
            "INSERT INTO runs_records VALUES ('shop', 'b', 'sha512:{}', 1, 0)",
            "0".repeat(64)
        ),
        format!(
            "INSERT INTO runs_records VALUES ('shop', 'b', 'sha256:{}', 1, 0)",
            "0".repeat(63)
        ),
        format!(
            "INSERT INTO runs_records VALUES ('shop', 'b', 'sha256:{}', 1, 0)",
            "A".repeat(64)
        ),
        format!(
            "INSERT INTO runs_records VALUES ('shop', 'b', 'sha256:{}' || char(0) || 'zz', 1, 0)",
            "0".repeat(64)
        ),
        "INSERT INTO runs_keys VALUES ('shop', 'orders', '', 'a')".to_owned(),
        "INSERT INTO runs_keys VALUES ('shop', 'orders', 'order-43', 'b')".to_owned(),
        "INSERT INTO runs_started VALUES ('audit', 'a', '{}', 'noon')".to_owned(),
        "INSERT INTO runs_parts VALUES ('shop', 'b', 'run', '', '', 1, '{}')".to_owned(),
        "INSERT INTO runs_parts VALUES ('shop', 'a', 'tokens', 't', '0', 0, '{}')".to_owned(),
        "INSERT INTO runs_parts VALUES ('shop', 'a', 'tokens', 't', '0', 9223372036854775808, '{}')"
            .to_owned(),
        format!("INSERT INTO runs_records VALUES (x'73686f70', 'b', '{DIGEST}', 1, 0)"),
        "INSERT INTO runs_keys VALUES ('shop', 'orders', x'6b', 'a')".to_owned(),
        "UPDATE runs_started SET started = x'7b7d'".to_owned(),
        "INSERT INTO runs_parts VALUES ('shop', 'a', 'tokens', 't', '0', 1, x'7b7d')".to_owned(),
        "INSERT INTO runs_occurrences VALUES ('shop', 'b', 2, 'noon', '{}')".to_owned(),
        "INSERT INTO runs_occurrences VALUES ('shop', 'a', 1, 'noon', '{}')".to_owned(),
        "INSERT INTO runs_occurrences VALUES ('shop', 'a', 3, 'noon', x'7b7d')".to_owned(),
        "INSERT INTO runs_progress VALUES ('shop', 'b', 0, 1)".to_owned(),
        "UPDATE runs_progress SET taken = -1".to_owned(),
        "UPDATE runs_progress SET given = 0, taken = 0".to_owned(),
        "UPDATE runs_progress SET taken = 3".to_owned(),
        "UPDATE runs_progress SET space = x'73686f70'".to_owned(),
        format!("INSERT INTO runs_attempts VALUES ('shop', 'k2', 'b', 'pay', '1', '{COMPARED}', NULL, 0, 'wait', '{COMPARED}', '{{}}')"),
        "UPDATE runs_attempts SET ended = 2".to_owned(),
        "UPDATE runs_attempts SET ready_at = '2026-12-23T12:00:00Z'".to_owned(),
        "UPDATE runs_attempts SET ready_at = '2026-12-23T12:00:00.00000000éZ'".to_owned(),
        "UPDATE runs_attempts SET ready_at = '2026-12-23T12:00:00.0000000éZ'".to_owned(),
        format!("UPDATE runs_attempts SET ready_at = '{COMPARED}' || char(0) || 'x'"),
        "UPDATE runs_attempts SET kind = x'706179'".to_owned(),
        "UPDATE runs_attempts SET first_limit = 'held'".to_owned(),
        "UPDATE runs_attempts SET first_limit = 'Lost'".to_owned(),
        "UPDATE runs_attempts SET first_limit = x'77616974'".to_owned(),
        "UPDATE runs_attempts SET first_limit_at = '2026-12-23T12:00:00Z'".to_owned(),
        "UPDATE runs_attempts SET first_limit_at = '2026-12-23T12:00:00.00000000éZ'".to_owned(),
        "UPDATE runs_attempts SET first_limit_at = '2026-12-23T12:00:00.0000000éZ'".to_owned(),
        format!("UPDATE runs_attempts SET first_limit_at = '{COMPARED}' || char(0) || 'x'"),
        format!("INSERT INTO runs_timers VALUES ('shop', 'b', 't', '{COMPARED}')"),
        "UPDATE runs_timers SET at = '2026-12-23T12:00:00Z'".to_owned(),
        "UPDATE runs_timers SET at = '2026-12-23T12:00:00.00000000éZ'".to_owned(),
        "UPDATE runs_timers SET at = '2026-12-23T12:00:00.0000000éZ'".to_owned(),
        format!("UPDATE runs_timers SET at = '{COMPARED}' || char(0) || 'x'"),
        "UPDATE runs_timers SET key = x'74'".to_owned(),
        "INSERT INTO runs_runner VALUES (2, 'temporal')".to_owned(),
        "UPDATE runs_runner SET runner = x'6c6f63616c'".to_owned(),
    ]
}

/// An attempt's `handed_out_at` and its `attempt` each hold a NULL, as an attempt that is not handed out and one whose run has ended do.
///
/// Scenario: in a database with runs' tables and one row in each, the attempt's instant of its hand-out is written NULL, and then its text.
///
/// Expected behavior:
/// - each is kept.
#[test]
fn an_attempt_holds_no_hand_out_and_no_text_as_nulls() {
    let connection = seeded();
    for (table, column) in NULLABLE {
        assert_eq!(
            connection
                .execute_batch(&format!("UPDATE {table} SET {column} = NULL"))
                .map_err(|error| error.sqlite_error_code()),
            Ok(()),
            "{column}"
        );
    }
}

/// A start whose key begins with U+0000 is kept, since its key is a text of one character at least (starts §3), though SQLite's `length` of a text stops at its first U+0000.
///
/// Scenario: an adapter keeps a start of the run `a` with the key of U+0000 and then `k`; then a start of the run `b` with the same key, and the run that the key names.
///
/// Expected behavior:
/// - the first start is kept;
/// - the second is answered with `a`, and the key names `a`.
#[test]
fn a_key_that_begins_with_u_0000_is_kept_and_names_its_run() {
    let tables = in_memory();
    let opening = "\u{0}k";

    assert_eq!(
        (
            at_once(tables.start(&shop(), &start("a", Some(opening)))),
            at_once(tables.start(&shop(), &start("b", Some(opening)))),
            at_once(tables.named(&shop(), &orders(), &key(opening))),
        ),
        (
            Some(Ok(Keep::Kept)),
            Some(Ok(Keep::Named(RunId("a".to_owned())))),
            Some(Ok(Some(RunId("a".to_owned())))),
        )
    );
}

/// Returns a database with runs' tables and one row in each, all of the run `a` in `shop`, its attempt handed out, and the store's runner, `local`.
fn seeded() -> Connection {
    let connection = made();
    connection
        .execute_batch(&format!(
            "PRAGMA foreign_keys = ON;
             INSERT INTO runs_records VALUES ('shop', 'a', '{DIGEST}', 1, 0);
             INSERT INTO runs_keys VALUES ('shop', 'orders', 'order-42', 'a');
             INSERT INTO runs_started VALUES ('shop', 'a', '{{}}', '2026-12-23T12:00:00Z');
             INSERT INTO runs_parts VALUES ('shop', 'a', 'run', '', '', 1, '{{}}');
             INSERT INTO runs_occurrences VALUES ('shop', 'a', 2, '2026-12-23T12:00:00Z', '{{}}');
             INSERT INTO runs_progress VALUES ('shop', 'a', 1, 2);
             INSERT INTO runs_attempts VALUES ('shop', 'k', 'a', 'pay', '1', '{COMPARED}', '{COMPARED}', 0, 'deadline', '{COMPARED}', '{{}}');
             INSERT INTO runs_timers VALUES ('shop', 'a', 't', '{COMPARED}');
             INSERT INTO runs_runner VALUES (1, 'local');"
        ))
        .unwrap();
    connection
}

/// Returns the first column of each row that `sql` reads of `connection`, given `argument`.
fn names(connection: &Connection, sql: &str, argument: &str) -> Vec<String> {
    let mut statement = connection.prepare(sql).unwrap();
    statement
        .query_map([argument], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

/// Asserts that `connection` refuses `row` as a broken constraint, and that `table` holds as many rows after as before.
fn refused(connection: &Connection, table: &str, row: &str) {
    let count = || -> i64 {
        connection
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .unwrap()
    };
    let before = count();
    let refused = connection.execute_batch(row).err();
    assert_eq!(
        refused.as_ref().and_then(sqlite::Error::sqlite_error_code),
        Some(ErrorCode::ConstraintViolation),
        "{row}"
    );
    assert_eq!(count(), before, "{row}");
}
