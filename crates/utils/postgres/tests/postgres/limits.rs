// SPDX-License-Identifier: Apache-2.0
//! How long a call may take: the database answers a wait on a lock, and ends a transaction whose next call does not come, at limits of its own; a call that is not answered, a `ROLLBACK` among it, is given up at the pool's, and its connection is closed; the time of a take is counted in the first call alone; and a move has no limit.
//!
//! No case turns on how fast it is run. A call that must be answered has the patient limit, or is asked again where it was given up ([`taken`], [`begun`]); and one that must be given up asks for what no pause of the test brings.

use std::num::NonZeroUsize;
use std::sync::Mutex;
use std::sync::mpsc::channel;
use std::time::Duration;

use kinegraph_postgres::{
    Connection, Fault, Moved, NotCommitted, Pool, Statement, Transaction, forward,
};
use tokio::time::{Instant, timeout_at};

use crate::place::{both, database, first, moving, plain, process, row, run, said_to};
use crate::relay::{Way, relayed};

/// The limit of the pools whose calls are given up.
pub(crate) const HURRIED: Duration = Duration::from_millis(800);

/// A statement that takes half a second, by which a take of a pool of one connection waits for most of [`HURRIED`].
const HOLDING: [Statement<'static>; 1] = [plain("SELECT pg_catalog.pg_sleep(0.5)")];

/// What takes the database's own limits off, for one transaction, so that the pool's limit is the first that a statement after them meets.
const UNLIMITED: [Statement<'static>; 2] = [
    plain("SET LOCAL statement_timeout = 0"),
    plain("SET LOCAL idle_in_transaction_session_timeout = 0"),
];

/// A statement that is not answered before a pool of [`HURRIED`] gives it up.
const LONG: Statement<'static> = plain("SELECT pg_catalog.pg_sleep(3)");

/// The database's own limits, as they stand for the transaction that asks: of the wait for its next call, and of a statement, each in milliseconds.
const OWN: &str = "SELECT array_agg(setting ORDER BY name) FROM pg_catalog.pg_settings \
     WHERE name IN ('statement_timeout', 'idle_in_transaction_session_timeout')";

/// Returns a connection of `pool`, taken again where the take was given up.
pub(crate) async fn taken(pool: &Pool) -> Connection {
    loop {
        match pool.take().await {
            Ok(connection) => return connection,
            Err(fault) => assert_eq!(fault, Fault::Waited),
        }
    }
}

/// Returns a write on a connection that `taking` gives, of which `statements` were sent, begun again on another where the call was given up.
async fn begun<T: Future<Output = Connection>>(
    taking: impl Fn() -> T,
    statements: &[Statement<'_>],
) -> Transaction {
    loop {
        match taking().await.write().send(statements).await {
            Ok((writing, _)) => return writing,
            Err(fault) => assert_eq!(fault, Fault::Waited),
        }
    }
}

/// Returns a connection of `pool` with the process of the database that serves it, taken again where the take or the reading was given up.
async fn served(pool: &Pool) -> (Connection, i32) {
    let asked = [plain("SELECT pg_catalog.pg_backend_pid()")];
    loop {
        match taken(pool).await.read().commit(&asked).await {
            Ok((connection, answers)) => return (connection, first(&answers).get(0)),
            Err(why) => assert_eq!(why.into_fault(), Fault::Waited),
        }
    }
}

/// Returns the connection of `pool`, a pool of one, for which a take waited as long as [`HOLDING`] takes, and when that take began; again where it was given up.
async fn waited_for(pool: &Pool) -> (Connection, Instant) {
    loop {
        let held = taken(pool).await;
        let began = Instant::now();
        let (_, waited) = both(
            Box::pin(async { held.read().commit(&HOLDING).await.map(drop) }),
            Box::pin(pool.take()),
        )
        .await;
        match waited {
            Ok(connection) => return (connection, began),
            Err(fault) => assert_eq!(fault, Fault::Waited),
        }
    }
}

/// The database's two limits are nine tenths of the pool's, for a write and for a read, and stand for the transaction alone; the longest limit that a caller can give is one that the database and the clock take; and a move sets neither.
///
/// Scenario: on a pool of one connection whose limit is 30 seconds, and on another whose limit is the longest that a duration holds, a write and a read each read the database's two limits; then a move, on the first's connection, writes in a table whether the two are the session's own.
///
/// Expected behavior:
/// - under 30 seconds each is 27 seconds, and under the longest each is the longest that the database takes;
/// - in the move both are the session's own.
#[test]
fn a_transaction_sets_the_database_s_two_limits_for_itself_alone() {
    let Some(tests) = database("limited") else {
        return;
    };
    let seen = tests.schema.table("seen");
    let looked = format!(
        "CREATE TABLE {seen} AS SELECT setting = reset_val AS its_own FROM pg_catalog.pg_settings \
         WHERE name IN ('statement_timeout', 'idle_in_transaction_session_timeout')"
    );
    let pools = [tests.limit, Duration::MAX].map(|limit| {
        let mut limited = (*tests).clone();
        (limited.connections, limited.limit) = (NonZeroUsize::MIN, limit);
        Pool::new(&limited).unwrap()
    });

    let (limits, its_own) = run(async {
        let mut limits = Vec::new();
        for pool in &pools {
            for begin in [Connection::write, Connection::read] {
                let transaction = begin(pool.take().await.unwrap());
                let (_, answers) = transaction.commit(&[plain(OWN)]).await.unwrap();
                limits.push(first(&answers).get::<_, Vec<String>>(0));
            }
        }
        (moving(&pools[0], &tests.schema, &[&looked]).await).unwrap();
        let counted = format!("SELECT count(*) FILTER (WHERE its_own) FROM {seen}");
        let its_own: i64 = row(&pools[0], &counted).await.get(0);
        (limits, its_own)
    });

    let (nine_tenths, longest) = (["27000"; 2], ["2147483647"; 2]);
    assert_eq!(limits, [nine_tenths, nine_tenths, longest, longest]);
    assert_eq!(its_own, 2);
}

/// A write that waits on a lock until the database's own limit is refused by the database: nothing of it is ever kept, and its connection is used again.
///
/// Scenario: another transaction locks a table; on a pool of one connection, a write sets the database's limit of a statement to a fifth of a second, far below the pool's, and commits a row into the table; the lock is let go, and the pool's connection is taken again and its process read.
///
/// Expected behavior:
/// - the write is `Never`, with `57014`, a statement that was cancelled;
/// - the connection taken again is served by the same process.
#[test]
fn a_wait_on_a_lock_is_refused_at_the_database_s_own_limit_on_its_connection() {
    let Some(tests) = database("lockwait") else {
        return;
    };
    let mut one = (*tests).clone();
    one.connections = NonZeroUsize::MIN;
    let table = tests.schema.table("kept");

    let (refused, same) = run(async {
        let (pool, other) = (Pool::new(&one).unwrap(), Pool::new(&tests).unwrap());
        said_to(&other, &[&format!("CREATE TABLE {table} (k integer)")]).await;
        let (held, before) = process(pool.take().await.unwrap()).await;
        let holder = other.take().await.unwrap().write();
        let locking = format!("LOCK TABLE {table}");
        let (holder, _) = holder.send(&[plain(&locking)]).await.unwrap();
        let insert = format!("INSERT INTO {table} VALUES (1)");
        let waits = [plain("SET LOCAL statement_timeout = 200"), plain(&insert)];
        let refused = held.write().commit(&waits).await.map(drop);
        holder.rollback().await.unwrap();
        let (_, after) = process(pool.take().await.unwrap()).await;
        (refused, after == before)
    });

    assert!(
        matches!(
            &refused,
            Err(NotCommitted::Never(Fault::Failed { sqlstate: Some(sqlstate), said: _ })) if sqlstate == "57014"
        ),
        "{refused:?}"
    );
    assert!(same);
}

/// A transaction whose next call does not come is ended by the database, and what it wrote and locked goes with it.
///
/// Scenario: a write on a pool whose limit is short writes a row, and its transaction is held, with nothing more asked; another transaction, whose limit is three seconds, locks the table whole, which waits for the write to end; the write is then committed, and the rows of the table are counted.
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
    hurried.limit = HURRIED;

    let (late, rows) = run(async {
        let (pool, other) = (Pool::new(&hurried).unwrap(), Pool::new(&tests).unwrap());
        said_to(&other, &[&format!("CREATE TABLE {table} (k integer)")]).await;
        let insert = format!("INSERT INTO {table} VALUES (1)");
        let writing = begun(|| taken(&pool), &[plain(&insert)]).await;
        said_to(&other, &[&format!("LOCK TABLE {table}")]).await;
        let late = writing.commit(&[plain("SELECT 1")]).await.map(drop);
        let counted = format!("SELECT count(*) FROM {table}");
        let rows: i64 = row(&other, &counted).await.get(0);
        (late.map_err(NotCommitted::into_fault), rows)
    });

    assert!(
        matches!(
            late,
            Err(Fault::Unreachable {
                sqlstate: _,
                said: _
            })
        ),
        "{late:?}"
    );
    assert_eq!(rows, 0);
}

/// A call that is not answered is given up at the pool's limit, a write's and a read's alike, and its connection goes back to no caller.
///
/// Scenario: on a pool of one connection whose limit is short, a write sends, and a read commits, a statement that is not answered by then, each after the database's own limits are taken off; before each, and after both, the connection's process is read.
///
/// Expected behavior:
/// - each is `Waited`;
/// - the three processes are three.
#[test]
fn a_call_that_is_not_answered_is_given_up_at_the_limit() {
    let Some(mut tests) = database("unanswered") else {
        return;
    };
    (tests.connections, tests.limit) = (NonZeroUsize::MIN, HURRIED);
    let [no_statement, no_wait] = UNLIMITED;
    let long = [no_statement, no_wait, LONG];

    let (written, read, mut processes) = run(async {
        let pool = Pool::new(&tests).unwrap();
        let (held, first) = served(&pool).await;
        let written = held.write().send(&long).await.map(drop);
        let (held, second) = served(&pool).await;
        let read = held.read().commit(&long).await.map(drop);
        let (_, third) = served(&pool).await;
        (written, read, vec![first, second, third])
    });

    assert_eq!(written, Err(Fault::Waited));
    assert_eq!(read.map_err(NotCommitted::into_fault), Err(Fault::Waited));
    processes.sort_unstable();
    processes.dedup();
    assert_eq!(processes.len(), 3);
}

/// What a call that was given up had locked is let go once the database is done with it, though the database's own limits would end nothing: its connection is closed, and not only kept from the pool.
///
/// Scenario: a write on a pool whose limit is short takes the database's own limits off, writes a row, and then waits for a table that another transaction holds; once it is given up, the other lets go, and the table of the row is locked whole, by a transaction whose limit is three seconds.
///
/// Expected behavior:
/// - the write is `Waited`;
/// - the lock is given.
#[test]
fn a_call_that_is_given_up_lets_go_of_what_it_locked() {
    let Some(mut tests) = database("letgo") else {
        return;
    };
    tests.limit = Duration::from_secs(3);
    let (table, gate) = (tests.schema.table("kept"), tests.schema.table("gate"));
    let mut hurried = (*tests).clone();
    hurried.limit = HURRIED;

    let (given_up, locked) = run(async {
        let (pool, other) = (Pool::new(&hurried).unwrap(), Pool::new(&tests).unwrap());
        let made = [&table, &gate].map(|name| format!("CREATE TABLE {name} (k integer)"));
        said_to(&other, &made.each_ref().map(String::as_str)).await;
        let (locking, gated) = (format!("LOCK TABLE {table}"), format!("LOCK TABLE {gate}"));
        let holder = other.take().await.unwrap().write();
        let (holder, _) = holder.send(&[plain(&gated)]).await.unwrap();
        let insert = format!("INSERT INTO {table} VALUES (1)");
        let [no_statement, no_wait] = UNLIMITED;
        let waits = [no_statement, no_wait, plain(&insert), plain(&gated)];
        let given_up = (taken(&pool).await.write().send(&waits).await).map(drop);
        holder.rollback().await.unwrap();
        let locked = other.take().await.unwrap().write();
        let locked = locked.commit(&[plain(&locking)]).await.map(drop);
        (given_up, locked)
    });

    assert_eq!(given_up, Err(Fault::Waited));
    assert_eq!(locked, Ok(()));
}

/// A `ROLLBACK` that is not answered is given up within the limit of its call, whose answer is the refusal that it followed; and its connection goes back to no caller.
///
/// Scenario: a pool of one connection, whose limit is two seconds, reaches the database through a relay that passes no `ROLLBACK` on; its connection's process is read, and a write on it sends a statement that divides by zero, bounded by three seconds of the test's own; then a connection is taken again and its process read.
///
/// Expected behavior:
/// - the call ends within the test's bound, with `22012`;
/// - the connection taken next answers, and is served by another process.
#[test]
fn a_rollback_that_is_not_answered_is_given_up_with_its_call() {
    let Some(mut tests) = database("norollback") else {
        return;
    };
    (tests.connections, tests.limit) = (NonZeroUsize::MIN, Duration::from_secs(2));
    let (kept, blocked) = channel::<()>();
    let blocked = Mutex::new(blocked);
    let place = relayed(&tests, move |way, piece| {
        if way == Way::Asked && piece.windows(9).any(|bytes| bytes == b"ROLLBACK\0") {
            let _ = blocked.lock().unwrap().recv();
        }
    });

    let (refused, same) = run(async {
        let pool = Pool::new(&place).unwrap();
        let (held, before) = served(&pool).await;
        let bound = Instant::now() + Duration::from_secs(3);
        let refused = timeout_at(bound, held.write().send(&[plain("SELECT 1 / 0")])).await;
        let (_, after) = process(pool.take().await.unwrap()).await;
        (refused.map(|sent| sent.map(drop)), after == before)
    });
    drop(kept);

    assert!(
        matches!(
            &refused,
            Ok(Err(Fault::Failed { sqlstate: Some(sqlstate), said: _ })) if sqlstate == "22012"
        ),
        "{refused:?}"
    );
    assert!(!same);
}

/// The time that a take waited is counted in the first call of the connection that it gave: the two together are given up at the limit.
///
/// Scenario: a take of a pool of one connection, whose limit is short, waits for most of it; a statement that is not answered by then is sent on the connection, after the database's own limits are taken off, bounded by the limit from when the take began and a quarter of it more.
///
/// Expected behavior:
/// - the call ends within the test's bound, `Waited`;
/// - the take and the call took the limit together at least.
#[test]
fn the_time_of_a_take_is_counted_in_the_first_call() {
    let Some(mut tests) = database("counted") else {
        return;
    };
    (tests.connections, tests.limit) = (NonZeroUsize::MIN, HURRIED);
    let [no_statement, no_wait] = UNLIMITED;

    let (given_up, took) = run(async {
        let pool = Pool::new(&tests).unwrap();
        let (connection, began) = waited_for(&pool).await;
        let long = [no_statement, no_wait, LONG];
        let bound = began + HURRIED + HURRIED / 4;
        let given_up = timeout_at(bound, connection.write().send(&long)).await;
        (given_up.map(|sent| sent.map(drop)), began.elapsed())
    });

    assert_eq!(given_up, Ok(Err(Fault::Waited)));
    assert!(took >= HURRIED, "{took:?}");
}

/// What a take waited is counted in no call after the first: each has the whole limit.
///
/// Scenario: a take of a pool of one connection, whose limit is short, waits for most of it; a write on the connection takes the database's own limits off in one call, and in the next sends a statement that is not answered by the limit.
///
/// Expected behavior:
/// - the second call is `Waited`, and took the limit at least.
#[test]
fn a_call_after_the_first_has_the_whole_limit() {
    let Some(mut tests) = database("whole") else {
        return;
    };
    (tests.connections, tests.limit) = (NonZeroUsize::MIN, HURRIED);

    let (given_up, took) = run(async {
        let pool = Pool::new(&tests).unwrap();
        let writing = begun(async || waited_for(&pool).await.0, &UNLIMITED).await;
        let began = Instant::now();
        let given_up = writing.send(&[LONG]).await.map(drop);
        (given_up, began.elapsed())
    });

    assert_eq!(given_up, Err(Fault::Waited));
    assert!(took >= HURRIED, "{took:?}");
}

/// A move takes as long as it needs, past the limit of the pool and past the database's own.
///
/// Scenario: a schema is moved forward, on a pool whose limit is short, by one move that takes longer than it and makes a table.
///
/// Expected behavior:
/// - the move is made: the store is found at 0 and left at 1.
#[test]
fn a_move_outlasts_the_limit() {
    let Some(mut tests) = database("longmove") else {
        return;
    };
    tests.limit = HURRIED;
    let made = format!(
        "SELECT pg_catalog.pg_sleep(1.2); CREATE TABLE {} (a integer)",
        tests.schema.table("one")
    );

    let moved = run(async {
        let pool = Pool::new(&tests).unwrap();
        forward(taken(&pool).await, &tests.schema, &[&made]).await
    });

    assert_eq!(
        moved.map(|(_, moved)| moved),
        Ok(Moved { found: 0, left: 1 })
    );
}
