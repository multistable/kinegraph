// SPDX-License-Identifier: Apache-2.0
//! A transaction is never handed to another caller open: one that its caller leaves, or whose call its caller gives up, takes its connection out of the pool; and one whose statement the database refuses is rolled back, and its connection kept.

use std::num::NonZeroUsize;
use std::time::Duration;

use kinegraph_postgres::{Fault, Pool};

use crate::place::{database, plain, process, row, run, said_to};

/// A transaction that its caller leaves before its end is not handed to the next caller open: its connection is taken out of the pool, and what it wrote is not kept.
///
/// Scenario: a pool of one connection makes a table, takes its connection, begins a write that writes a row, and drops the transaction and the connection without committing; then a connection is taken, its process read, and the table's rows counted.
///
/// Expected behavior:
/// - the connection taken next is served by another process;
/// - the table holds no row.
#[test]
fn a_transaction_that_its_caller_leaves_is_not_handed_on_open() {
    let Some(mut tests) = database("left") else {
        return;
    };
    tests.connections = NonZeroUsize::MIN;
    let table = tests.schema.table("kept");

    let (renewed, rows) = run(async {
        let pool = Pool::new(&tests).unwrap();
        said_to(&pool, &[&format!("CREATE TABLE {table} (k integer)")]).await;
        let mut held = pool.take().await.unwrap();
        let before = process(&mut held).await;
        held.write()
            .send(&[plain(&format!("INSERT INTO {table} VALUES (1)"))])
            .await
            .map(drop)
            .unwrap();
        drop(held);
        let renewed = process(&mut pool.take().await.unwrap()).await != before;
        let rows: i64 = row(&pool, &format!("SELECT count(*) FROM {table}"))
            .await
            .get(0);
        (renewed, rows)
    });

    assert!(renewed);
    assert_eq!(rows, 0);
}

/// A call that its caller gives up while it waits leaves its transaction open, and its connection is taken out of the pool: what it would have written is not kept.
///
/// Scenario: a pool of one connection makes a table; a connection of a pool of its own begins a write that locks the table and holds it; the first pool's connection is taken and begins a write that writes a row into the table, a call that waits for the lock, given up after 300 milliseconds; the lock is let go, and a connection is taken, its process read, and the table's rows counted.
///
/// Expected behavior:
/// - the call is given up;
/// - the connection taken next is served by another process;
/// - the table holds no row.
#[test]
fn a_call_that_its_caller_gives_up_is_not_handed_on() {
    let Some(mut tests) = database("givenup") else {
        return;
    };
    tests.connections = NonZeroUsize::MIN;
    let table = tests.schema.table("kept");

    let (given_up, renewed, rows) = run(async {
        let pool = Pool::new(&tests).unwrap();
        let locker = Pool::new(&tests).unwrap();
        said_to(&pool, &[&format!("CREATE TABLE {table} (k integer)")]).await;
        let mut locking = locker.take().await.unwrap();
        let (lock, _) = locking
            .write()
            .send(&[plain(&format!("LOCK TABLE {table}"))])
            .await
            .unwrap();
        let mut held = pool.take().await.unwrap();
        let before = process(&mut held).await;
        let insert = format!("INSERT INTO {table} VALUES (1)");
        let given_up = tokio::time::timeout(
            Duration::from_millis(300),
            held.write().send(&[plain(&insert)]),
        )
        .await
        .is_err();
        drop(held);
        lock.rollback().await.unwrap();
        let renewed = process(&mut pool.take().await.unwrap()).await != before;
        let rows: i64 = row(&pool, &format!("SELECT count(*) FROM {table}"))
            .await
            .get(0);
        (given_up, renewed, rows)
    });

    assert!(given_up);
    assert!(renewed);
    assert_eq!(rows, 0);
}

/// A call whose statement the database refuses rolls its transaction back before it answers, so the connection is clean and goes back to the pool.
///
/// Scenario: a pool of one connection makes a table, takes its connection, begins a write that writes a row, and sends a statement that divides by zero; the connection is dropped, taken again, and its process read; it commits a second row, and the table's rows are counted.
///
/// Expected behavior:
/// - the call is `Failed`, with the code `22012`;
/// - the connection taken next is served by the same process;
/// - the table holds one row, the second.
#[test]
fn a_call_that_the_database_refuses_rolls_back_and_keeps_its_connection() {
    let Some(mut tests) = database("refusedcall") else {
        return;
    };
    tests.connections = NonZeroUsize::MIN;
    let table = tests.schema.table("kept");

    let (refused, same, kept) = run(async {
        let pool = Pool::new(&tests).unwrap();
        said_to(&pool, &[&format!("CREATE TABLE {table} (k integer)")]).await;
        let mut held = pool.take().await.unwrap();
        let before = process(&mut held).await;
        let (writing, _) = held
            .write()
            .send(&[plain(&format!("INSERT INTO {table} VALUES (1)"))])
            .await
            .unwrap();
        let refused = writing
            .send(&[plain("SELECT 1 / 0")])
            .await
            .map(|(_, rows)| rows.len());
        drop(held);
        let mut again = pool.take().await.unwrap();
        let same = process(&mut again).await == before;
        again
            .write()
            .commit(&[plain(&format!("INSERT INTO {table} VALUES (2)"))])
            .await
            .unwrap();
        drop(again);
        let kept: i32 = row(&pool, &format!("SELECT sum(k)::integer FROM {table}"))
            .await
            .get(0);
        (refused, same, kept)
    });

    assert!(
        matches!(&refused, Err(Fault::Failed { sqlstate: Some(sqlstate), said: _ }) if sqlstate == "22012"),
        "{refused:?}"
    );
    assert!(same);
    assert_eq!(kept, 2);
}
