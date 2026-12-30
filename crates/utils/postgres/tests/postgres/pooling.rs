// SPDX-License-Identifier: Apache-2.0
//! The pool: a take past its count, or one whose connection is not answered, waits for the pool's limit and is refused; a connection that the database ended, or that a call found lost, is not handed out again; and no statement is sent a second time.

use std::io::Read as _;
use std::net::TcpListener;
use std::num::NonZeroUsize;
use std::thread;
use std::time::{Duration, Instant};

use kinegraph_postgres::{Fault, NotCommitted, Pool, Statement, Type};

use crate::place::{database, plain, process, row, run, said_to};

/// The limit of the pools of the tests whose takes are refused.
const WAIT: Duration = Duration::from_secs(2);

/// A take past the pool's count waits for a connection for the pool's limit, and is then refused; the connection, once given back, is taken again.
///
/// Scenario: a pool of one connection, whose limit is two seconds, takes it and holds it; a second take is made, bounded by ten seconds of the test's own; the first is given back, and a third take is made.
///
/// Expected behavior:
/// - the second take ends within the test's bound, `Waited`;
/// - it waited at least two seconds;
/// - the third is the connection that the first held, served by the same process of the database.
#[test]
fn a_take_past_the_pool_s_count_waits_for_the_limit_and_is_refused() {
    let Some(mut tests) = database("waiting") else {
        return;
    };
    tests.connections = NonZeroUsize::MIN;
    tests.limit = WAIT;

    let (refused, waited, same) = run(async {
        let pool = Pool::new(&tests).unwrap();
        let (held, before) = process(pool.take().await.unwrap()).await;
        #[expect(
            clippy::disallowed_methods,
            reason = "the test measures the wait that it judges"
        )]
        let started = Instant::now();
        let refused = tokio::time::timeout(Duration::from_secs(10), pool.take())
            .await
            .map(|taken| taken.map(drop));
        let waited = started.elapsed();
        drop(held);
        let (_, again) = process(pool.take().await.unwrap()).await;
        (refused, waited, again == before)
    });

    assert_eq!(refused, Ok(Err(Fault::Waited)));
    assert!(waited >= WAIT, "{waited:?}");
    assert!(same);
}

/// A connection that the database ended while a caller held it fails the caller's call, is not handed out again, and the call's statement is sent no second time.
///
/// Scenario: a pool of one connection makes a table; it takes its connection, and the process that serves it is ended by `pg_terminate_backend` from a pool of its own, which waits for the process to end; a row is then written on the held connection and committed; the connection is dropped, another is taken, and the rows of the table are counted.
///
/// Expected behavior:
/// - the process ended;
/// - the write is `Unreachable`;
/// - the connection taken next is served by another process;
/// - the table holds no row.
#[test]
fn a_connection_that_the_database_ended_is_not_handed_out_again_and_nothing_is_sent_twice() {
    let Some(mut tests) = database("ended") else {
        return;
    };
    tests.connections = NonZeroUsize::MIN;
    let table = tests.schema.table("kept");

    let (ended, written, renewed, rows) = run(async {
        let pool = Pool::new(&tests).unwrap();
        let other = Pool::new(&tests).unwrap();
        said_to(&pool, &[&format!("CREATE TABLE {table} (k integer)")]).await;
        let (held, before) = process(pool.take().await.unwrap()).await;
        let ended = end(&other, before).await;
        let written = held
            .write()
            .commit(&[plain(&format!("INSERT INTO {table} VALUES (1)"))])
            .await
            .map(drop)
            .map_err(NotCommitted::into_fault);
        let (_, after) = process(pool.take().await.unwrap()).await;
        let renewed = after != before;
        let rows: i64 = row(&pool, &format!("SELECT count(*) FROM {table}"))
            .await
            .get(0);
        (ended, written, renewed, rows)
    });

    assert!(ended);
    assert!(
        matches!(
            written,
            Err(Fault::Unreachable {
                sqlstate: _,
                said: _
            })
        ),
        "{written:?}"
    );
    assert!(renewed);
    assert_eq!(rows, 0);
}

/// A connection that the database ended while it was free in the pool is not handed out: the next take is served by another process, and its call is answered.
///
/// Scenario: a pool of one connection takes it, reads its process and gives it back; the process is ended by `pg_terminate_backend` from a pool of its own, which waits for it to end; the test's task yields once, and a connection is taken and its process read.
///
/// Expected behavior:
/// - the process ended;
/// - the connection taken next answers, and is served by another process.
#[test]
fn a_connection_that_the_database_ended_while_it_was_free_is_not_handed_out() {
    let Some(mut tests) = database("endedfree") else {
        return;
    };
    tests.connections = NonZeroUsize::MIN;

    let (ended, renewed) = run(async {
        let pool = Pool::new(&tests).unwrap();
        let other = Pool::new(&tests).unwrap();
        let (_, before) = process(pool.take().await.unwrap()).await;
        let ended = end(&other, before).await;
        tokio::task::yield_now().await;
        let (_, after) = process(pool.take().await.unwrap()).await;
        (ended, after != before)
    });

    assert!(ended);
    assert!(renewed);
}

/// A connection on which a call failed as lost goes back to no caller, though its socket is open: what a call met that says a connection is lost is judged by its code.
///
/// Scenario: a pool of one connection takes it, reads its process, and commits a statement that raises an error with the code `57P01`, which the database gives as it ends a session; the connection is dropped, another is taken, and its process read.
///
/// Expected behavior:
/// - the call is `Unreachable`, with the code and the words that the statement raised;
/// - the connection taken next is served by another process.
#[test]
fn a_connection_on_which_a_call_failed_as_lost_is_not_handed_out_again() {
    let Some(mut tests) = database("lost") else {
        return;
    };
    tests.connections = NonZeroUsize::MIN;

    let (failed, renewed) = run(async {
        let pool = Pool::new(&tests).unwrap();
        let (held, before) = process(pool.take().await.unwrap()).await;
        let failed = held
            .write()
            .commit(&[plain(
                "DO $$ BEGIN RAISE EXCEPTION 'ended' USING ERRCODE = '57P01'; END $$",
            )])
            .await
            .map(drop)
            .map_err(NotCommitted::into_fault);
        let (_, after) = process(pool.take().await.unwrap()).await;
        (failed, after != before)
    });

    assert_eq!(
        failed,
        Err(Fault::Unreachable {
            sqlstate: Some("57P01".to_owned()),
            said: "ended".to_owned()
        })
    );
    assert!(renewed);
}

/// A take is bounded by the pool's limit while it makes a connection, as while it waits for a free one: a database that takes the connection and answers nothing does not hold the take past the limit.
///
/// Scenario: a listener of the test's own takes each connection and answers nothing; a pool of one connection to it, whose limit is two seconds, takes one, bounded by ten seconds of the test's own.
///
/// Expected behavior:
/// - the take ends within the test's bound, `Waited`;
/// - the listener took the connection, and the pool closed it.
#[test]
fn a_take_that_makes_a_connection_that_is_not_answered_waits_for_the_limit_and_is_refused() {
    let Some(mut tests) = database("silent") else {
        return;
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    tests.host = "127.0.0.1".to_owned();
    tests.port = listener.local_addr().unwrap().port();
    tests.connections = NonZeroUsize::MIN;
    tests.limit = WAIT;
    let silent = thread::spawn(move || {
        let (mut taken, _) = listener.accept()?;
        taken.read_to_end(&mut Vec::new())
    });

    let refused = run(async {
        let pool = Pool::new(&tests).unwrap();
        tokio::time::timeout(Duration::from_secs(10), pool.take())
            .await
            .map(|taken| taken.map(drop))
    });

    assert_eq!(refused, Ok(Err(Fault::Waited)));
    assert!(silent.join().unwrap().is_ok());
}

/// A pool is made outside any runtime, and needs none until it is taken from: making it opens no connection and asks for no runtime.
///
/// Scenario: a pool is made on the test's thread, where no runtime runs; a runtime is then started, and a connection is taken from the pool on it and its process read.
///
/// Expected behavior:
/// - the pool is made;
/// - the take, on the runtime, answers.
#[test]
fn a_pool_made_outside_any_runtime_is_taken_from_on_one() {
    let Some(tests) = database("noruntime") else {
        return;
    };

    let pool = Pool::new(&tests).unwrap();
    let served = run(async {
        let (_, served) = process(pool.take().await.unwrap()).await;
        served
    });

    assert!(served > 0);
}

/// Ends the database's process `process` from a connection of `pool`, waiting up to ten seconds for it to end, and returns whether it ended.
async fn end(pool: &Pool, process: i32) -> bool {
    let wait: i64 = 10_000;
    let (_, answers) = pool
        .take()
        .await
        .unwrap()
        .write()
        .commit(&[Statement {
            text: "SELECT pg_catalog.pg_terminate_backend($1, $2)",
            parameters: &[(&process, Type::INT4), (&wait, Type::INT8)],
        }])
        .await
        .unwrap();
    answers[0][0].get(0)
}
