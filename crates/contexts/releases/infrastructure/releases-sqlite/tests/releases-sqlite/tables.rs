// SPDX-License-Identifier: Apache-2.0
//! releases' tables: each is named for releases, and each refuses what its types, checks and keys do not admit.

use sqlite::{Connection, ErrorCode, memory};

use kinegraph_releases_sqlite::{KEEP_DEPLOYMENTS, MAKE_TABLES};

/// Returns a database in memory in which releases' two moves alone were made, so its version stays 0.
fn made() -> Connection {
    let connection = memory().unwrap();
    connection.execute_batch(MAKE_TABLES).unwrap();
    connection.execute_batch(KEEP_DEPLOYMENTS).unwrap();
    connection
}

/// Every table and index that releases' moves make is named for releases, and belongs to a table of releases.
///
/// Scenario: releases' two moves are made in a new database, and the name of each table and index that the database holds is read from `sqlite_schema` with the table that it belongs to, SQLite's own indexes among them.
///
/// Expected behavior:
/// - each name starts `releases_`, or, of an index that SQLite makes for a key, `sqlite_autoindex_releases_`;
/// - each belongs to a table whose name starts `releases_`, and there are the ten tables.
#[test]
fn every_name_that_releases_move_makes_is_releases_own() {
    let connection = made();
    let mut statement = connection
        .prepare("SELECT name, tbl_name, type FROM sqlite_schema ORDER BY name")
        .unwrap();
    let names: Vec<(String, String, String)> = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();

    let own = |name: &str| {
        name.starts_with("releases_") || name.starts_with("sqlite_autoindex_releases_")
    };
    let foreign: Vec<_> = (names.iter())
        .filter(|(name, table, _)| !own(name) || !table.starts_with("releases_"))
        .collect();
    let tables = names.iter().filter(|(_, _, kind)| kind == "table").count();
    assert_eq!((foreign, tables), (Vec::new(), 10));
}

/// Each table refuses a value of another type than its column's, a number out of its range, a digest not of its form, a place below 0, a manifest or a live revision of no revision kept, a record, a label, evidence or a change of no deployment, a `prune` other than 0 and 1, a change's word or a list of what differs other than its three, a revision changed to of no change or of no revision kept, a name of what differs of no change, a NULL in any column, and a second row of one key.
///
/// Scenario: in a database with releases' tables, one revision kept, two deployments, the record of the first, and its change of `orders`, a row is written for each: a deployment numbered 0, and one past 2³² − 1; a number written as a text that is no whole number; a revision whose digest is not written as deployments §1 writes one, by its hash's name, its length, its digits, and a NUL after its 64 digits; a manifest at a place below 0, and one of a revision not kept; a live revision not kept; a record whose `prune` is 2, and one of no deployment; a label and evidence of no record; a change whose word is `removed`, and one of no record; a revision changed to of no change, and one of no revision kept; a name of what differs in the list `edges`, one at a place below 0, and one of no change; a record whose instant is a blob, and evidence that is a blob; and, in each other table, a blob in a text column that no check or key refuses: a label's text, a change's workflow, a name of what differs, a document, a space's name, a manifest, and, with foreign keys off so that only its type refuses it, a live digest and a digest changed to. The two with foreign keys off are written last. Then, for each table, in a database with one row in each table, the table's row is written again; and, once it is taken out of the table, written with a NULL in each of its columns in turn, as the database reports the columns of each table.
///
/// Expected behavior:
/// - each is refused as a broken constraint.
#[test]
fn each_table_refuses_what_its_types_checks_and_keys_do_not_admit() {
    let connection = made();
    let digest = format!("sha256:{}", "0".repeat(64));
    connection
        .execute(
            "INSERT INTO releases_revisions VALUES ('shop', 'orders', ?1, '{}')",
            [&digest],
        )
        .unwrap();
    connection
        .execute_batch(
            "INSERT INTO releases_deployments VALUES ('shop', 1), ('shop', 2);
             INSERT INTO releases_made VALUES ('shop', 1, 'dev', '2026-12-27T09:30:00Z', 0);
             INSERT INTO releases_changes VALUES ('shop', 1, 'orders', 'changed');",
        )
        .unwrap();

    for row in rows(&digest) {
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
        let seeded = seeded(&digest);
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

/// Returns the rows that [`each_table_refuses_what_its_types_checks_and_keys_do_not_admit`] writes one at a time, over the revision of `digest` kept, two deployments, the record of the first and its change of `orders`, each of which a table refuses.
fn rows(digest: &str) -> Vec<String> {
    let other = format!("sha256:{}", "1".repeat(64));
    vec![
        "INSERT INTO releases_deployments VALUES ('shop', 0)".to_owned(),
        "INSERT INTO releases_deployments VALUES ('shop', 4294967296)".to_owned(),
        "INSERT INTO releases_deployments VALUES ('shop', 'one')".to_owned(),
        format!(
            "INSERT INTO releases_revisions VALUES ('shop', 'orders', 'sha512:{}', '{{}}')",
            "0".repeat(64)
        ),
        format!(
            "INSERT INTO releases_revisions VALUES ('shop', 'orders', 'sha256:{}', '{{}}')",
            "0".repeat(63)
        ),
        format!(
            "INSERT INTO releases_revisions VALUES ('shop', 'orders', 'sha256:{}', '{{}}')",
            "A".repeat(64)
        ),
        format!("INSERT INTO releases_revisions VALUES ('shop', 'refunds', '{other}', x'7b7d')"),
        format!("INSERT INTO releases_manifests VALUES ('shop', 'orders', '{digest}', -1, '{{}}')"),
        format!("INSERT INTO releases_manifests VALUES ('shop', 'orders', '{other}', 0, '{{}}')"),
        format!("INSERT INTO releases_live VALUES ('shop', 'refunds', '{digest}')"),
        format!(
            "INSERT INTO releases_revisions VALUES ('shop', 'orders', 'sha256:{}' || char(0) || 'zz', '{{}}')",
            "0".repeat(64)
        ),
        "INSERT INTO releases_made VALUES ('shop', 2, 'dev', '2026-12-27T09:30:00Z', 2)".to_owned(),
        "INSERT INTO releases_made VALUES ('shop', 3, 'dev', '2026-12-27T09:30:00Z', 0)".to_owned(),
        "INSERT INTO releases_labels VALUES ('shop', 2, 'commit', '4fc4313')".to_owned(),
        "INSERT INTO releases_evidence VALUES ('shop', 2, '{}')".to_owned(),
        "INSERT INTO releases_changes VALUES ('shop', 1, 'refunds', 'removed')".to_owned(),
        "INSERT INTO releases_changes VALUES ('shop', 2, 'orders', 'added')".to_owned(),
        format!("INSERT INTO releases_changed_to VALUES ('shop', 2, 'orders', '{digest}')"),
        format!("INSERT INTO releases_changed_to VALUES ('shop', 1, 'orders', '{other}')"),
        "INSERT INTO releases_differs VALUES ('shop', 1, 'orders', 'edges', 0, 'start')".to_owned(),
        "INSERT INTO releases_differs VALUES ('shop', 1, 'orders', 'nodes', -1, 'start')"
            .to_owned(),
        "INSERT INTO releases_differs VALUES ('shop', 2, 'orders', 'nodes', 0, 'start')".to_owned(),
        "INSERT INTO releases_made VALUES ('shop', 2, 'dev', x'00', 0)".to_owned(),
        "INSERT INTO releases_evidence VALUES ('shop', 1, x'7b7d')".to_owned(),
        "INSERT INTO releases_labels VALUES ('shop', 1, 'commit', x'34666334333133')".to_owned(),
        "INSERT INTO releases_changes VALUES ('shop', 1, x'726566756e6473', 'added')".to_owned(),
        "INSERT INTO releases_differs VALUES ('shop', 1, 'orders', 'nodes', 0, x'6d616b65')"
            .to_owned(),
        "INSERT INTO releases_deployments VALUES (x'73686f70', 1)".to_owned(),
        format!("INSERT INTO releases_manifests VALUES ('shop', 'orders', '{digest}', 0, x'7b7d')"),
        "PRAGMA foreign_keys = OFF; INSERT INTO releases_live VALUES ('shop', 'orders', x'00')"
            .to_owned(),
        "PRAGMA foreign_keys = OFF; INSERT INTO releases_changed_to VALUES ('shop', 1, 'orders', x'00')"
            .to_owned(),
    ]
}

/// Returns a database with releases' tables and one row in each, all of one revision of `digest`.
fn seeded(digest: &str) -> Connection {
    let connection = made();
    connection
        .execute_batch(&format!(
            "INSERT INTO releases_deployments VALUES ('shop', 1);
             INSERT INTO releases_revisions VALUES ('shop', 'orders', '{digest}', '{{}}');
             INSERT INTO releases_manifests VALUES ('shop', 'orders', '{digest}', 0, '{{}}');
             INSERT INTO releases_live VALUES ('shop', 'orders', '{digest}');
             INSERT INTO releases_made VALUES ('shop', 1, 'dev', '2026-12-27T09:30:00Z', 0);
             INSERT INTO releases_labels VALUES ('shop', 1, 'commit', '4fc4313');
             INSERT INTO releases_evidence VALUES ('shop', 1, '{{}}');
             INSERT INTO releases_changes VALUES ('shop', 1, 'orders', 'changed');
             INSERT INTO releases_changed_to VALUES ('shop', 1, 'orders', '{digest}');
             INSERT INTO releases_differs VALUES ('shop', 1, 'orders', 'nodes', 0, 'make');"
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
