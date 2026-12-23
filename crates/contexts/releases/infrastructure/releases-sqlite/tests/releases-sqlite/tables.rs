// SPDX-License-Identifier: Apache-2.0
//! releases' tables: each is named for releases, and each refuses what its types, checks and keys do not admit.

use sqlite::{Connection, ErrorCode, memory};

use kinegraph_releases_sqlite::MAKE_TABLES;

/// Returns a database in memory in which releases' move alone was made, so its version stays 0.
fn made() -> Connection {
    let connection = memory().unwrap();
    connection.execute_batch(MAKE_TABLES).unwrap();
    connection
}

/// Every table and index that releases' move makes is named for releases, and belongs to a table of releases.
///
/// Scenario: releases' move is made in a new database, and the name of each table and index that the database holds is read from `sqlite_schema` with the table that it belongs to, SQLite's own indexes among them.
///
/// Expected behavior:
/// - each name starts `releases_`, or, of an index that SQLite makes for a key, `sqlite_autoindex_releases_`;
/// - each belongs to a table whose name starts `releases_`, and there are the four tables.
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
    assert_eq!((foreign, tables), (Vec::new(), 4));
}

/// Each table refuses a value of another type than its column's, a number out of its range, a digest not of its form, a place below 0, and a manifest or a live revision of no revision kept.
///
/// Scenario: in a database with releases' tables and one revision kept, a row is written for each: a deployment numbered 0, and one past 2³² − 1; a number written as a text that is no whole number; a revision whose digest is not written as deployments §1 writes one, by its hash's name, its length, its digits, and a NUL after its 64 digits; a manifest at a place below 0, and one of a revision not kept; a live revision not kept; and, in each table, a blob in a text column that no check covers: a document, a space's name, a manifest, and, with foreign keys off so that only its type refuses it, a live digest. The last is written last.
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
    let other = format!("sha256:{}", "1".repeat(64));
    let rows = [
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
        "INSERT INTO releases_deployments VALUES (x'73686f70', 1)".to_owned(),
        format!("INSERT INTO releases_manifests VALUES ('shop', 'orders', '{digest}', 0, x'7b7d')"),
        "PRAGMA foreign_keys = OFF; INSERT INTO releases_live VALUES ('shop', 'orders', x'00')"
            .to_owned(),
    ];

    for row in rows {
        let refused = connection.execute_batch(&row).err();
        assert_eq!(
            refused.as_ref().and_then(sqlite::Error::sqlite_error_code),
            Some(ErrorCode::ConstraintViolation),
            "{row}"
        );
    }
}
