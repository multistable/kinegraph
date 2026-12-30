// SPDX-License-Identifier: Apache-2.0
//! How long a call may take: the database answers a wait on a lock, and ends a transaction whose next call does not come, at limits of its own; a call that is not answered is given up at the pool's; the time of a take is counted in the first call alone; and a move has no limit.

use std::num::NonZeroUsize;
use std::time::{Duration, Instant};

use kinegraph_postgres::{Fault, Moved, NotCommitted, Pool, Statement};

use crate::place::{both, database, moving, plain, process, row, run, said_to};

/// What takes the database's own limit of a statement off, for one transaction, so that the pool's limit is the first that a statement after it meets.
const UNLIMITED: &str = "SET LOCAL statement_timeout = 0";

/// A statement that takes a second and a half, three quarters of the limit of the pools that it is asked on.
const HOLDING: [Statement<'static>; 1] = [plain("SELECT pg_catalog.pg_sleep(1.5)")];

/// A write that waits on a lock is refused by the database at its own limit, before the pool's passes: nothing of it is ever kept, its connection is used again, and the limits do not stay on it.
///
/// Scenario: a store is made, with a table; another transaction locks the table; a write into it is committed on a pool of one connection whose limit is two and a half seconds; the lock is let go, and the pool's connection is taken again and its process read; and a move, which sets no limit, writes in a table whether the two limits of its session are the session's own.
///
/// Expected behavior:
/// - the write is `Never`, with `57014`, a statement that was cancelled;
/// - the connection taken again is served by the same process;
/// - both limits are the session's own.
#[test]
fn a_wait_on_a_lock_is_refused_at_the_database_s_own_limit_on_its_connection() {
    let Some(tests) = database("lockwait") else {
        return;
    };
    let mut hurried = (*tests).clone();
    hurried.connections = NonZeroUsize::MIN;
    hurried.limit = Duration::from_millis(2500);
    let (table, seen) = (tests.schema.table("kept"), tests.schema.table("seen"));
    let made = format!("CREATE TABLE {table} (k integer)");
    let looked = format!(
        "CREATE TABLE {seen} AS SELECT setting = reset_val AS its_own FROM pg_catalog.pg_settings \
         WHERE name IN ('statement_timeout', 'idle_in_transaction_session_timeout')"
    );

    let (refused, same, its_own) = run(async {
        let (pool, other) = (Pool::new(&hurried).unwrap(), Pool::new(&tests).unwrap());
        moving(&other, &tests.schema, &[&made]).await.unwrap();
        let (held, before) = process(pool.take().await.unwrap()).await;
        let holder = other.take().await.unwrap().write();
        let locking = format!("LOCK TABLE {table}");
        let (holder, _) = holder.send(&[plain(&locking)]).await.unwrap();
        let insert = format!("INSERT INTO {table} VALUES (1)");
        let refused = (held.write().commit(&[plain(&insert)]).await).map(drop);
        holder.rollback().await.unwrap();
        let (_, after) = process(pool.take().await.unwrap()).await;
        (moving(&pool, &tests.schema, &[&made, &looked]).await).unwrap();
        let counted = format!("SELECT count(*) FILTER (WHERE its_own) FROM {seen}");
        let its_own: i64 = row(&pool, &counted).await.get(0);
        (refused, after == before, its_own)
    });

    assert!(
        matches!(
            &refused,
            Err(NotCommitted::Never(Fault::Failed { sqlstate: Some(sqlstate), said: _ })) if sqlstate == "57014"
        ),
        "{refused:?}"
    );
    assert!(same);
    assert_eq!(its_own, 2);
}

/// A transaction whose next call does not come is ended by the database, and what it wrote and locked goes with it.
///
/// Scenario: a write on a pool whose limit is half a second writes a row, and its transaction is held, with nothing more asked; another transaction, whose limit is three seconds, locks the table whole, which waits for the write to end; the write is then committed, and the rows of the table are counted.
///
/// Expected behavior:
/// - the lock is given, while the transaction is still held;
/// - the commit is `Unreachable`;
/// - the table holds no row.
#[test]
fn a_transaction_whose_next_call_does_not_come_is_ended_by_the_database() {
    let Some(mut tests) = database("idle") else {
        return;
    };
    tests.limit = Duration::from_secs(3);
    let table = tests.schema.table("kept");
    let mut hurried = (*tests).clone();
    hurried.limit = Duration::from_millis(500);

    let (late, rows) = run(async {
        let (pool, other) = (Pool::new(&hurried).unwrap(), Pool::new(&tests).unwrap());
        said_to(&other, &[&format!("CREATE TABLE {table} (k integer)")]).await;
        let insert = format!("INSERT INTO {table} VALUES (1)");
        let writing = pool.take().await.unwrap().write();
        let (writing, _) = writing.send(&[plain(&insert)]).await.unwrap();
        said_to(&other, &[&format!("LOCK TABLE {table}")]).await;
        let late = writing.commit(&[plain("SELECT 1")]).await.map(drop);
        let counted = format!("SELECT count(*) FROM {table}");
        let rows: i64 = row(&other, &counted).await.get(0);
        (late.map_err(NotCommitted::into_fault), rows)
    });

    assert!(
        matches!(late, Err(Fault::Unreachable { said: _ })),
        "{late:?}"
    );
    assert_eq!(rows, 0);
}

/// A call that is not answered is given up at the pool's limit, a write's and a read's alike, and its connection goes back to no caller.
///
/// Scenario: on a pool of one connection whose limit is half a second, a write sends, and a read commits, a statement that takes three seconds, each after the database's own limit is taken off; before each, and after both, the connection's process is read.
///
/// Expected behavior:
/// - each is `Waited`;
/// - the three processes are three.
#[test]
fn a_call_that_is_not_answered_is_given_up_at_the_limit() {
    let Some(mut tests) = database("unanswered") else {
        return;
    };
    tests.connections = NonZeroUsize::MIN;
    tests.limit = Duration::from_millis(500);
    let long = [plain(UNLIMITED), plain("SELECT pg_catalog.pg_sleep(3)")];

    let (written, read, mut processes) = run(async {
        let pool = Pool::new(&tests).unwrap();
        let (held, first) = process(pool.take().await.unwrap()).await;
        let written = held.write().send(&long).await.map(drop);
        let (held, second) = process(pool.take().await.unwrap()).await;
        let read = held.read().commit(&long).await.map(drop);
        let (_, third) = process(pool.take().await.unwrap()).await;
        (written, read, vec![first, second, third])
    });

    assert_eq!(written, Err(Fault::Waited));
    assert_eq!(read.map_err(NotCommitted::into_fault), Err(Fault::Waited));
    processes.sort_unstable();
    processes.dedup();
    assert_eq!(processes.len(), 3);
}

/// The time that a take waited is counted in the first call of the connection that it gave: the two together are given up at the limit.
///
/// Scenario: a pool of one connection, whose limit is two seconds, answers a statement that takes a second and a half; meanwhile a take waits for the connection, and a statement of three seconds is sent on it, after the database's own limit is taken off.
///
/// Expected behavior:
/// - the call is `Waited`;
/// - the take and the call took two seconds together at least, and less than three.
#[test]
fn the_time_of_a_take_is_counted_in_the_first_call() {
    let Some(mut tests) = database("counted") else {
        return;
    };
    tests.connections = NonZeroUsize::MIN;
    tests.limit = Duration::from_secs(2);

    let (given_up, took) = run(async {
        let pool = Pool::new(&tests).unwrap();
        let held = pool.take().await.unwrap();
        #[expect(
            clippy::disallowed_methods,
            reason = "the test measures the time that it judges"
        )]
        let began = Instant::now();
        let long = [plain(UNLIMITED), plain("SELECT pg_catalog.pg_sleep(3)")];
        let ((), given_up) = both(
            Box::pin(async { held.read().commit(&HOLDING).await.map(drop).unwrap() }),
            Box::pin(async {
                pool.take()
                    .await
                    .unwrap()
                    .write()
                    .send(&long)
                    .await
                    .map(drop)
            }),
        )
        .await;
        (given_up, began.elapsed())
    });

    assert_eq!(given_up, Err(Fault::Waited));
    assert!(took >= Duration::from_secs(2), "{took:?}");
    assert!(took < Duration::from_secs(3), "{took:?}");
}

/// What a take waited is counted in no call after the first: each has the whole limit.
///
/// Scenario: a pool of one connection, whose limit is two seconds, answers a statement that takes a second and a half; meanwhile a take waits for the connection, and a write on it is sent one statement, and commits one that takes a second.
///
/// Expected behavior:
/// - the write is committed.
#[test]
fn a_call_after_the_first_has_the_whole_limit() {
    let Some(mut tests) = database("whole") else {
        return;
    };
    tests.connections = NonZeroUsize::MIN;
    tests.limit = Duration::from_secs(2);

    let committed = run(async {
        let pool = Pool::new(&tests).unwrap();
        let held = pool.take().await.unwrap();
        let ((), committed) = both(
            Box::pin(async { held.read().commit(&HOLDING).await.map(drop).unwrap() }),
            Box::pin(async {
                let writing = pool.take().await.unwrap().write();
                let (writing, _) = writing.send(&[plain("SELECT 1")]).await.unwrap();
                let second = [plain("SELECT pg_catalog.pg_sleep(1)")];
                writing.commit(&second).await.map(drop)
            }),
        )
        .await;
        committed
    });

    assert_eq!(committed, Ok(()));
}

/// A move takes as long as it needs, past the limit of the pool and past the database's own.
///
/// Scenario: a schema is moved forward, on a pool whose limit is a second, by one move that takes a second and a half and makes a table.
///
/// Expected behavior:
/// - the move is made: the store is found at 0 and left at 1.
#[test]
fn a_move_outlasts_the_limit() {
    let Some(mut tests) = database("longmove") else {
        return;
    };
    tests.limit = Duration::from_secs(1);
    let made = format!(
        "SELECT pg_catalog.pg_sleep(1.5); CREATE TABLE {} (a integer)",
        tests.schema.table("one")
    );

    let moved = run(async {
        let pool = Pool::new(&tests).unwrap();
        moving(&pool, &tests.schema, &[&made]).await
    });

    assert_eq!(moved, Ok(Moved { found: 0, left: 1 }));
}
