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

/// A table of the version's name is a store's only where it is an ordinary table whose column `one` is a `boolean` and whose column `version` is a `bigint`, with one row, which holds a version: any other is no store, whether it is read or moved, and is left as it stood.
///
/// Scenario: the test's schema is given a table `store_version` with a store's two columns and one row, at 3, and none of the guards of a store's, and what stands is read. Then, for each shape, the schema is made again with `store_version` alone, which differs from that table in one thing: it has no column `version`; that column is a text, or an `integer`; it has no column `one`; that column is an `integer`; its row holds a null, or −1; it has no row, or two; or it is a view. One more is another program's, with a text beside its `version` and two rows. The schema's columns and the rows are read; what stands is read; the schema is moved forward by one move; and its columns and rows are read again.
///
/// Expected behavior:
/// - the table with a store's two columns and one row is a store, at 3;
/// - each shape is `NotAStore`, as what stands and as the move's answer;
/// - the schema's columns and the rows of each are, after both, as they were before.
#[test]
fn a_table_of_the_version_s_name_that_holds_no_version_is_no_store_and_is_left() {
    let Some(tests) = database("anothers") else {
        return;
    };
    let schema = &tests.schema;
    let quoted = schema.quoted();
    let version = schema.table("store_version");
    let made = format!("CREATE TABLE {} (a integer)", schema.table("made"));
    let store = format!("CREATE TABLE {version} AS SELECT true AS one, 3::bigint AS version");
    let shapes = [
        ("TABLE", "SELECT true AS one, 3::bigint AS id"),
        ("TABLE", "SELECT true AS one, '3'::text AS version"),
        ("TABLE", "SELECT true AS one, 3::integer AS version"),
        ("TABLE", "SELECT 3::bigint AS version"),
        ("TABLE", "SELECT 1::integer AS one, 3::bigint AS version"),
        ("TABLE", "SELECT true AS one, null::bigint AS version"),
        ("TABLE", "SELECT true AS one, (-1)::bigint AS version"),
        (
            "TABLE",
            "SELECT true AS one, 3::bigint AS version WHERE false",
        ),
        (
            "TABLE",
            "SELECT a % 2 = 0 AS one, a::bigint AS version FROM generate_series(0, 1) AS a",
        ),
        ("VIEW", "SELECT true AS one, 3::bigint AS version"),
        (
            "TABLE",
            "SELECT 'x'::text AS name, a::bigint AS version FROM generate_series(0, 1) AS a",
        ),
    ];

    let (store, answers) = run(async {
        let pool = Pool::new(&tests).unwrap();
        said_to(&pool, &[&store]).await;
        let store = stands(&pool, schema).await;
        let mut answers = Vec::new();
        for (kind, query) in shapes {
            said_to(
                &pool,
                &[
                    &format!("DROP SCHEMA {quoted} CASCADE"),
                    &format!("CREATE SCHEMA {quoted}"),
                    &format!("CREATE {kind} {version} AS {query}"),
                ],
            )
            .await;
            let before = held(&pool, schema).await;
            let stands = stands(&pool, schema).await;
            let moved = moving(&pool, schema, &[&made]).await;
            let after = held(&pool, schema).await;
            answers.push((kind, query, stands, moved, before, after));
        }
        (store, answers)
    });

    assert_eq!(store, Ok(Found::Store { version: 3 }));
    for (kind, query, stands, moved, before, after) in answers {
        assert_eq!(stands, Ok(Found::NotAStore), "{kind} {query}");
        assert_eq!(moved, Err(Fault::NotAStore), "{kind} {query}");
        assert_eq!(after, before, "{kind} {query}");
    }
}

/// Returns each column of `schema`, with its table and its type, and then each row of its `store_version`, as texts.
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
