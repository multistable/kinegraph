// SPDX-License-Identifier: Apache-2.0
//! A transaction is never handed to another caller open: one that its caller leaves, or whose call its caller gives up, takes its connection out of the pool; and one whose statement the database refuses, or whose end it refuses before it runs, is rolled back, and its connection kept.

use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use kinegraph_postgres::{Fault, NotCommitted, Pool};

use crate::place::{database, first, plain, process, row, run, said_to};
use crate::relay::{Way, relayed};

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
        let (held, before) = process(pool.take().await.unwrap()).await;
        held.write()
            .send(&[plain(&format!("INSERT INTO {table} VALUES (1)"))])
            .await
            .map(drop)
            .unwrap();
        let (_, after) = process(pool.take().await.unwrap()).await;
        let renewed = after != before;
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
        let (lock, _) = locker
            .take()
            .await
            .unwrap()
            .write()
            .send(&[plain(&format!("LOCK TABLE {table}"))])
            .await
            .unwrap();
        let (held, before) = process(pool.take().await.unwrap()).await;
        let insert = format!("INSERT INTO {table} VALUES (1)");
        let given_up = tokio::time::timeout(
            Duration::from_millis(300),
            held.write().send(&[plain(&insert)]),
        )
        .await
        .is_err();
        lock.rollback().await.unwrap();
        let (_, after) = process(pool.take().await.unwrap()).await;
        let renewed = after != before;
        let rows: i64 = row(&pool, &format!("SELECT count(*) FROM {table}"))
            .await
            .get(0);
        (given_up, renewed, rows)
    });

    assert!(given_up);
    assert!(renewed);
    assert_eq!(rows, 0);
}

/// A `send` whose statement the database refuses rolls its transaction back before it answers, so the connection is clean and goes back to the pool.
///
/// Scenario: a pool of one connection makes a table, takes its connection, begins a write that writes a row, and sends a statement that divides by zero; a connection is taken, and its process read; it commits a second row, and the table's rows are counted.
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
        let (held, before) = process(pool.take().await.unwrap()).await;
        let (writing, _) = held
            .write()
            .send(&[plain(&format!("INSERT INTO {table} VALUES (1)"))])
            .await
            .unwrap();
        let refused = writing
            .send(&[plain("SELECT 1 / 0")])
            .await
            .map(|(_, rows)| rows.len());
        let (again, after) = process(pool.take().await.unwrap()).await;
        let same = after == before;
        again
            .write()
            .commit(&[plain(&format!("INSERT INTO {table} VALUES (2)"))])
            .await
            .unwrap();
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

/// A transaction whose `COMMIT` or whose `ROLLBACK` the database refuses before it runs, as where a cancel meets it, is ended before its call answers, so the connection is clean and serves the next caller.
///
/// Scenario: for each of the two, a pool of one connection reaches the database through a relay that changes the word as it first goes by, so that the database refuses it; a write that wrote a row is ended by it, and then the connection's process is read by the next caller, and the table's rows are counted.
///
/// Expected behavior:
/// - each is refused with `42601`, the code of the word that is none, and the commit is `Never`;
/// - the next caller is answered, by the same process as before;
/// - the table holds no row.
#[test]
fn a_transaction_whose_end_is_refused_before_it_runs_is_ended_and_its_connection_is_clean() {
    for word in [b"COMMIT\0".as_slice(), b"ROLLBACK\0"] {
        let Some(mut tests) = database("refusedend") else {
            return;
        };
        tests.connections = NonZeroUsize::MIN;
        let table = tests.schema.table("kept");
        let met = AtomicBool::new(false);
        let place = relayed(&tests, move |way, piece| {
            let at = piece.windows(word.len()).position(|bytes| bytes == word);
            if let (Way::Asked, Some(at)) = (way, at)
                && !met.swap(true, Ordering::SeqCst)
            {
                piece[at] = b'_';
            }
        });

        let (refused, before, next, rows) = run(async {
            let (pool, through) = (Pool::new(&tests).unwrap(), Pool::new(&place).unwrap());
            said_to(&pool, &[&format!("CREATE TABLE {table} (k integer)")]).await;
            let asked = [plain("SELECT pg_catalog.pg_backend_pid()")];
            let writing = through.take().await.unwrap().write();
            let insert = format!("INSERT INTO {table} VALUES (1)");
            let (writing, _) = writing.send(&[plain(&insert)]).await.unwrap();
            let (writing, answers) = writing.send(&asked).await.unwrap();
            let before: i32 = first(&answers).get(0);
            let refused = if word.starts_with(b"COMMIT") {
                writing.commit(&[]).await.map(drop)
            } else {
                writing
                    .rollback()
                    .await
                    .map(drop)
                    .map_err(NotCommitted::Never)
            };
            let next = through.take().await.unwrap().read();
            let next = next.commit(&asked).await;
            let next = next.map(|(_, answers)| first(&answers).get::<_, i32>(0));
            let counted = format!("SELECT count(*) FROM {table}");
            let rows: i64 = row(&pool, &counted).await.get(0);
            (refused, before, next, rows)
        });

        assert!(
            matches!(
                &refused,
                Err(NotCommitted::Never(Fault::Failed { sqlstate: Some(sqlstate), said: _ })) if sqlstate == "42601"
            ),
            "{refused:?}"
        );
        assert_eq!((next, rows), (Ok(before), 0));
    }
}
