// SPDX-License-Identifier: Apache-2.0
//! A transaction's call sends its statements together and reads their answers together, `BEGIN` and `COMMIT` among them: one round trip; a read sees one state throughout and writes nothing, and a write sees what is committed between its statements.

use std::io::{Read as _, Write as _};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use kinegraph_postgres::{Connection, Database, Fault, Pool, Statement, ToSql, Transaction, Type};

use crate::place::{database, first, plain, row, run, said_to};

/// Which way a piece of bytes went through the relay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// From the client to the database.
    Asked,
    /// From the database to the client.
    Answered,
}

/// A read transaction writes nothing: the database refuses a write in it.
///
/// Scenario: a table is made, and a read transaction commits a row into it.
///
/// Expected behavior:
/// - it is `Failed`, with the code `25006` of a write in a transaction that reads only.
#[test]
fn a_read_transaction_writes_nothing() {
    let Some(tests) = database("reading") else {
        return;
    };
    let table = tests.schema.table("kept");

    let written = run(async {
        let pool = Pool::new(&tests).unwrap();
        said_to(&pool, &[&format!("CREATE TABLE {table} (k integer)")]).await;
        pool.take()
            .await
            .unwrap()
            .read()
            .commit(&[plain(&format!("INSERT INTO {table} VALUES (1)"))])
            .await
            .map(drop)
    });

    assert!(
        matches!(&written, Err(Fault::Failed { sqlstate: Some(sqlstate), said: _ }) if sqlstate == "25006"),
        "{written:?}"
    );
}

/// A read sees the rows of the database in one state throughout, while another connection changes one and commits.
///
/// Scenario: a table holds one row, 1; a read sends a statement that reads the row; another connection changes the row to 2 and commits; the same read sends the statement again; and a read begun after reads the row.
///
/// Expected behavior:
/// - the read finds 1, and then 1 again;
/// - the read begun after finds 2.
#[test]
fn a_read_sees_one_state_throughout() {
    let Some(tests) = database("onestate") else {
        return;
    };

    let (seen, after) = run(async {
        let pool = Pool::new(&tests).unwrap();
        let table = tests.schema.table("kept");
        let seen = around_a_change(&pool, &table, Connection::read).await;
        let after: i32 = row(&pool, &format!("SELECT k FROM {table}")).await.get(0);
        (seen, after)
    });

    assert_eq!(seen, (1, 1));
    assert_eq!(after, 2);
}

/// A write sees, at each of its statements, what was committed before that statement began.
///
/// Scenario: a table holds one row, 1; a write sends a statement that reads the row; another connection changes the row to 2 and commits; and the same write sends the statement again.
///
/// Expected behavior:
/// - the write finds 1, and then 2.
#[test]
fn a_write_sees_what_is_committed_between_its_statements() {
    let Some(tests) = database("between") else {
        return;
    };

    let seen = run(async {
        let pool = Pool::new(&tests).unwrap();
        around_a_change(&pool, &tests.schema.table("kept"), Connection::write).await
    });

    assert_eq!(seen, (1, 2));
}

/// Makes `table` with one row, 1, and returns what a transaction that `begin` begins reads of the row before and after another connection of `pool` changes it to 2 and commits.
async fn around_a_change(
    pool: &Pool,
    table: &str,
    begin: fn(Connection) -> Transaction,
) -> (i32, i32) {
    let reading = format!("SELECT k FROM {table}");
    said_to(
        pool,
        &[
            &format!("CREATE TABLE {table} (k integer)"),
            &format!("INSERT INTO {table} VALUES (1)"),
        ],
    )
    .await;
    let transaction = begin(pool.take().await.unwrap());
    let (transaction, before) = transaction.send(&[plain(&reading)]).await.unwrap();
    said_to(pool, &[&format!("UPDATE {table} SET k = 2")]).await;
    let (_, after) = transaction.commit(&[plain(&reading)]).await.unwrap();
    (first(&before).get(0), first(&after).get(0))
}

/// A call whose statement the driver cannot send sends nothing after it, `COMMIT` among them, so nothing of the call is committed, and is `Failed` with no code.
///
/// Scenario: a table is made; a write commits a row and then a statement whose parameter, a whole number, is given as a text; another commits a row and then a text that holds a NUL; and the table's rows are counted.
///
/// Expected behavior:
/// - each is `Failed`, with no code;
/// - the table holds no row.
#[test]
fn a_call_whose_statement_cannot_be_sent_sends_nothing_after_it() {
    let Some(tests) = database("unsent") else {
        return;
    };
    let table = tests.schema.table("kept");
    let insert = format!("INSERT INTO {table} VALUES (1)");
    let number: i64 = 2;
    let mistyped: [(&(dyn ToSql + Sync), Type); 1] = [(&number, Type::TEXT)];

    let (typed, encoded, rows) = run(async {
        let pool = Pool::new(&tests).unwrap();
        said_to(&pool, &[&format!("CREATE TABLE {table} (k integer)")]).await;
        let typed = pool
            .take()
            .await
            .unwrap()
            .write()
            .commit(&[
                plain(&insert),
                Statement {
                    text: "SELECT $1",
                    parameters: &mistyped,
                },
            ])
            .await
            .map(drop);
        let encoded = pool
            .take()
            .await
            .unwrap()
            .write()
            .commit(&[plain(&insert), plain("SELECT 'a\0b'")])
            .await
            .map(drop);
        let rows: i64 = row(&pool, &format!("SELECT count(*) FROM {table}"))
            .await
            .get(0);
        (typed, encoded, rows)
    });

    for unsent in [typed, encoded] {
        assert!(
            matches!(
                unsent,
                Err(Fault::Failed {
                    sqlstate: None,
                    said: _
                })
            ),
            "{unsent:?}"
        );
    }
    assert_eq!(rows, 0);
}

/// A call's statements, with `BEGIN` before them and `COMMIT` after them, go to the database together, and their answers come back together: the client asks once, and then only reads.
///
/// Scenario: a relay of the test's own stands between a pool and the tests' database and notes which way each piece of bytes goes; a connection is taken and answers one call; then a write commits three statements in one call.
///
/// Expected behavior:
/// - in the call of three statements, everything that the client sends goes before anything that the database answers: one run of asking, then one run of answers;
/// - the call answers three statements.
#[test]
fn a_call_s_statements_are_sent_together_and_answered_together() {
    let Some(tests) = database("together") else {
        return;
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let ways = Arc::new(Mutex::new(Vec::new()));
    let upstream = format!("{}:{}", tests.host, tests.port);
    let noted = Arc::clone(&ways);
    let relay = thread::spawn(move || {
        let (client, _) = listener.accept().unwrap();
        let database = TcpStream::connect(upstream).unwrap();
        let asking = carry(
            client.try_clone().unwrap(),
            database.try_clone().unwrap(),
            Way::Asked,
            Arc::clone(&noted),
        );
        carry(database, client, Way::Answered, noted);
        asking.join().unwrap();
    });
    let relayed = Database {
        host: "127.0.0.1".to_owned(),
        port,
        ..tests.clone()
    };

    let (turns, answered) = run(async {
        let pool = Pool::new(&relayed).unwrap();
        let (connection, _) = pool
            .take()
            .await
            .unwrap()
            .read()
            .commit(&[plain("SELECT 1")])
            .await
            .unwrap();
        let before = ways.lock().unwrap_or_else(PoisonError::into_inner).len();
        let answered = connection
            .write()
            .commit(&[plain("SELECT 1"), plain("SELECT 2"), plain("SELECT 3")])
            .await
            .unwrap()
            .1
            .len();
        let after = ways.lock().unwrap_or_else(PoisonError::into_inner)[before..].to_vec();
        let mut turns = after.clone();
        turns.dedup();
        (turns, answered)
    });
    drop(relay);

    assert_eq!(turns, [Way::Asked, Way::Answered]);
    assert_eq!(answered, 3);
}

/// Carries what `from` sends to `to`, noting each piece as `way` in `ways`, until `from` closes, and then closes `to`'s writing; on a thread of its own, which it returns.
fn carry(
    mut from: TcpStream,
    mut to: TcpStream,
    way: Way,
    ways: Arc<Mutex<Vec<Way>>>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut buffer = vec![0; 65_536];
        loop {
            let read = from.read(&mut buffer).unwrap_or(0);
            if read == 0 {
                let _ = to.shutdown(Shutdown::Write);
                return;
            }
            ways.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(way);
            if to.write_all(&buffer[..read]).is_err() {
                return;
            }
        }
    })
}
