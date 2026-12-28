// SPDX-License-Identifier: Apache-2.0
//! What stands where a store would be is one of four cases, and a schema that is not there is made by the first move forward.

use kinegraph_postgres::{Found, Moved, Pool, forward, found};

use crate::place::{database, run, said_to};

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
        let mut connection = pool.take().await.unwrap();
        let empty = found(&mut connection, schema).await;
        said_to(&pool, &[&format!("DROP SCHEMA {quoted}")]).await;
        let none = found(&mut connection, schema).await;
        let moved = forward(&mut connection, schema, &[&made]).await;
        let store = found(&mut connection, schema).await;
        said_to(
            &pool,
            &[
                &format!("DROP SCHEMA {quoted} CASCADE"),
                &format!("CREATE SCHEMA {quoted}"),
                &format!("CREATE TABLE {} (a integer)", schema.table("other")),
            ],
        )
        .await;
        (
            empty,
            none,
            moved,
            store,
            found(&mut connection, schema).await,
        )
    });

    assert_eq!(empty, Ok(Found::Empty));
    assert_eq!(none, Ok(Found::NoSchema));
    assert_eq!(moved, Ok(Moved { found: 0, left: 1 }));
    assert_eq!(store, Ok(Found::Store { version: 1 }));
    assert_eq!(other, Ok(Found::NotAStore));
}
