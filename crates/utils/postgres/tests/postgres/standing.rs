// SPDX-License-Identifier: Apache-2.0
//! What stands where a store would be is one of four cases, a table of the version's name that holds no version makes no store, a schema that is not there is made by the first move forward, and the table of the version that it makes is as it is stated.

use kinegraph_postgres::{Fault, Found, Moved, NotCommitted, Pool, Schema, Statement, Type};

use crate::place::{database, moving, plain, run, said_to, stands};

/// Each of the four cases of what stands is told apart, and a move forward makes the schema where the database has none.
///
/// Scenario: in the test's schema, made again and empty, what stands is read; the schema is dropped, and what stands is read; it is moved forward by one move that makes a table, and what stands is read; it is dropped, made again with a table of its own, and what stands is read.
///
/// Expected behavior:
/// - the empty schema is `Empty`;
/// - the dropped schema is `NoSchema`;
/// - the move finds 0 and leaves 1, and a store stands at 1;
/// - the schema with a table and no version is `NotAStore`.
#[test]
fn each_case_of_what_stands_is_told_apart() {
    let Some(tests) = database("standing") else {
        return;
    };
    let schema = &tests.schema;
    let quoted = schema.quoted();
    let made = format!("CREATE TABLE {} (a integer)", schema.table("made"));

    let (empty, none, moved, store, other) = run(async {
        let pool = Pool::new(&tests).unwrap();
        let empty = stands(&pool, schema).await;
        said_to(&pool, &[&format!("DROP SCHEMA {quoted}")]).await;
        let none = stands(&pool, schema).await;
        let moved = moving(&pool, schema, &[&made]).await;
        let store = stands(&pool, schema).await;
        said_to(
            &pool,
            &[
                &format!("DROP SCHEMA {quoted} CASCADE"),
                &format!("CREATE SCHEMA {quoted}"),
                &format!("CREATE TABLE {} (a integer)", schema.table("other")),
            ],
        )
        .await;
        (empty, none, moved, store, stands(&pool, schema).await)
    });

    assert_eq!(empty, Ok(Found::Empty));
    assert_eq!(none, Ok(Found::NoSchema));
    assert_eq!(moved, Ok(Moved { found: 0, left: 1 }));
    assert_eq!(store, Ok(Found::Store { version: 1 }));
    assert_eq!(other, Ok(Found::NotAStore));
}

/// A table of the version's name is a store's only where its column `version` is a `bigint` that holds a version: any other is no store, whether it is read or moved, and is left as it stood.
///
/// Scenario: for each shape, the test's schema is made again with a table `store_version` alone: with one column, `id`; with one, `version`, that is a text, an `integer`, a `bigint` that is null, and a `bigint` that is −1; and with a `bigint` and no row. The schema's columns and the table's rows are read; what stands is read; the schema is moved forward by one move; and its columns and rows are read again.
///
/// Expected behavior:
/// - each is `NotAStore`, as what stands and as the move's answer;
/// - the schema's columns and the table's rows are, after both, as they were before.
#[test]
fn a_table_of_the_version_s_name_that_holds_no_version_is_no_store_and_is_left() {
    let Some(tests) = database("anothers") else {
        return;
    };
    let schema = &tests.schema;
    let quoted = schema.quoted();
    let version = schema.table("store_version");
    let made = format!("CREATE TABLE {} (a integer)", schema.table("made"));
    let shapes = [
        ("id bigint", "VALUES (3)"),
        ("version text", "VALUES ('3')"),
        ("version integer", "VALUES (3)"),
        ("version bigint", "VALUES (null)"),
        ("version bigint", "VALUES (-1)"),
        ("version bigint", "SELECT 3 WHERE false"),
    ];

    let answers = run(async {
        let pool = Pool::new(&tests).unwrap();
        let mut answers = Vec::new();
        for (column, rows) in shapes {
            said_to(
                &pool,
                &[
                    &format!("DROP SCHEMA {quoted} CASCADE"),
                    &format!("CREATE SCHEMA {quoted}"),
                    &format!("CREATE TABLE {version} ({column})"),
                    &format!("INSERT INTO {version} {rows}"),
                ],
            )
            .await;
            let before = held(&pool, schema).await;
            let stands = stands(&pool, schema).await;
            let moved = moving(&pool, schema, &[&made]).await;
            let after = held(&pool, schema).await;
            answers.push((column, rows, stands, moved, before, after));
        }
        answers
    });

    for (column, rows, stands, moved, before, after) in answers {
        assert_eq!(stands, Ok(Found::NotAStore), "{column} {rows}");
        assert_eq!(moved, Err(Fault::NotAStore), "{column} {rows}");
        assert_eq!(after, before, "{column} {rows}");
    }
}

/// Returns each column of `schema`, with its table and its type, and then each row of its table `store_version`, as texts.
async fn held(pool: &Pool, schema: &Schema) -> Vec<String> {
    let columns = "SELECT concat_ws(' ', table_name, column_name, data_type) FROM information_schema.columns WHERE table_schema = $1 ORDER BY 1";
    let rows = format!("SELECT v::text FROM {} AS v", schema.table("store_version"));
    let name = schema.name();
    let (_, answers) = pool
        .take()
        .await
        .unwrap()
        .read()
        .commit(&[
            Statement {
                text: columns,
                parameters: &[(&name, Type::TEXT)],
            },
            plain(&rows),
        ])
        .await
        .unwrap();
    answers.iter().flatten().map(|row| row.get(0)).collect()
}

/// The table of the version that `forward` makes, which every later build reads, is as it is stated: its two columns, their types and their order, and its guards, which keep one row at most and a version from 0 to 2^32 − 1.
///
/// Scenario: an empty schema is moved forward by one move; the columns of its table of the version are read from the catalogue; then, each in a write of its own, a second row whose key is true is written, a row whose key is false, the version 4,294,967,296, the version −1, and the version 4,294,967,295.
///
/// Expected behavior:
/// - the columns are `one`, a `boolean`, then `version`, a `bigint`;
/// - the second row with a true key is `Failed` with `23505`, a key that is not unique;
/// - the row with a false key, and the versions 4,294,967,296 and −1, are each `Failed` with `23514`, a check that a row breaks;
/// - the version 4,294,967,295 is taken.
#[test]
fn the_table_of_the_version_is_as_it_is_stated() {
    let Some(tests) = database("format") else {
        return;
    };
    let schema = &tests.schema;
    let made = format!("CREATE TABLE {} (a integer)", schema.table("one"));
    let version = schema.table("store_version");
    let name = schema.name();
    let written = [
        format!("INSERT INTO {version} (one, version) VALUES (true, 1)"),
        format!("INSERT INTO {version} (one, version) VALUES (false, 1)"),
        format!("UPDATE {version} SET version = 4294967296"),
        format!("UPDATE {version} SET version = -1"),
        format!("UPDATE {version} SET version = 4294967295"),
    ];

    let (columns, answers) = run(async {
        let pool = Pool::new(&tests).unwrap();
        moving(&pool, schema, &[&made]).await.unwrap();
        let (_, read) = pool
            .take()
            .await
            .unwrap()
            .read()
            .commit(&[Statement {
                text: "SELECT column_name::text, data_type::text FROM information_schema.columns WHERE table_schema = $1 AND table_name = 'store_version' ORDER BY ordinal_position",
                parameters: &[(&name, Type::TEXT)],
            }])
            .await
            .unwrap();
        let columns: Vec<(String, String)> =
            read[0].iter().map(|row| (row.get(0), row.get(1))).collect();
        let mut answers = Vec::new();
        for text in &written {
            let answer = pool
                .take()
                .await
                .unwrap()
                .write()
                .commit(&[plain(text)])
                .await
                .map(drop);
            answers.push(answer.map_err(NotCommitted::into_fault).map_err(|fault| {
                if let Fault::Failed {
                    sqlstate: Some(sqlstate),
                    said: _,
                } = &fault
                {
                    sqlstate.clone()
                } else {
                    format!("{fault:?}")
                }
            }));
        }
        (columns, answers)
    });

    assert_eq!(
        columns,
        [
            ("one".to_owned(), "boolean".to_owned()),
            ("version".to_owned(), "bigint".to_owned())
        ]
    );
    assert_eq!(
        answers,
        [
            Err("23505".to_owned()),
            Err("23514".to_owned()),
            Err("23514".to_owned()),
            Err("23514".to_owned()),
            Ok(())
        ]
    );
}
