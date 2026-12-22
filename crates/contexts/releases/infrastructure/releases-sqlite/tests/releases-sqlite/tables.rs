// SPDX-License-Identifier: Apache-2.0
//! releases' tables: each is named for releases, and each refuses a row that no deployment makes.

use sqlite::{Connection, ErrorCode, memory};

use kinegraph_releases_sqlite::MAKE_TABLES;

/// Returns a database in memory in which releases' move alone was made, so its version stays 0.
fn made() -> Connection {
    let connection = memory().unwrap();
    connection.execute_batch(MAKE_TABLES).unwrap();
    connection
}

/// Every table and index that releases' move makes is named for releases.
///
/// Scenario: releases' move is made in a new database, and the table of each name that the database holds is read from `sqlite_schema`, SQLite's own indexes among them.
///
/// Expected behavior:
/// - each is of a table whose name starts `releases_`, and there are the four tables.
#[test]
fn every_name_that_releases_move_makes_is_releases_own() {
    let connection = made();
    let mut statement = connection
        .prepare("SELECT tbl_name, type FROM sqlite_schema ORDER BY name")
        .unwrap();
    let names: Vec<(String, String)> = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();

    let foreign: Vec<_> = (names.iter())
        .filter(|(table, _)| !table.starts_with("releases_"))
        .collect();
    let tables = names.iter().filter(|(_, kind)| kind == "table").count();
    assert_eq!((foreign, tables), (Vec::new(), 4));
}

/// Each table refuses a row that no deployment makes.
///
/// Scenario: in a database with releases' tables and one revision kept, a row is written for each value that a deployment never gives: a deployment numbered 0, and one past 2³² − 1; a number written as text; a revision whose digest is not written as deployments §1 writes one, by its hash's name, its length and its digits; a document that is no text; a manifest at a place below 0, and one of a revision not kept; a live revision not kept.
///
/// Expected behavior:
/// - each is refused as a broken constraint.
#[test]
fn each_table_refuses_a_row_that_no_deployment_makes() {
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
    ];

    for row in rows {
        let refused = connection.execute(&row, []).err();
        assert_eq!(
            refused.as_ref().and_then(sqlite::Error::sqlite_error_code),
            Some(ErrorCode::ConstraintViolation),
            "{row}"
        );
    }
}
