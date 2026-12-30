// SPDX-License-Identifier: Apache-2.0
//! What a commit answers: made; never made, where the database refused a statement, the commit itself or the `BEGIN` before them, or a statement was not sent; and not settled, where `COMMIT` was sent and no answer says what became of it.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::time::Duration;

use kinegraph_postgres::{Fault, NotCommitted, Pool};

use crate::limits::{HURRIED, taken};
use crate::losing::{Lost, losing};
use crate::place::{database, plain, process, row, run, said_to};
use crate::relay::{Way, relayed};

/// How the database answers that a commit is made: the kind of the message, its length and its words.
const MADE: &[u8] = b"C\0\0\0\x0bCOMMIT\0";

/// A commit is answered as made where the transaction is kept, and as one that never will be made where the database refused it, in a statement or as it was committed, or where a statement of it was not sent.
///
/// Scenario: a table refuses, as a transaction commits, a number that it holds already. Four writes are committed: one of the number 1; one of the number 2 and then a statement that divides by zero; one of the number 1 again; and one of the number 3 and then a text that holds a NUL, which the driver cannot send. The numbers of the table are then read.
///
/// Expected behavior:
/// - the first is made;
/// - the second and the third are `Never`, with the codes `22012` and `23505`;
/// - the fourth is `Never`, and `Failed` with no code;
/// - the table holds 1 alone.
#[test]
fn a_commit_is_made_or_refused_and_never_made() {
    let Some(tests) = database("made") else {
        return;
    };
    let table = tests.schema.table("kept");

    let (answers, kept) = run(async {
        let pool = Pool::new(&tests).unwrap();
        said_to(
            &pool,
            &[&format!(
                "CREATE TABLE {table} (k integer UNIQUE DEFERRABLE INITIALLY DEFERRED)"
            )],
        )
        .await;
        let mut answers = Vec::new();
        for (number, then) in [
            (1, "SELECT 1"),
            (2, "SELECT 1 / 0"),
            (1, "SELECT 1"),
            (3, "SELECT 'a\0b'"),
        ] {
            answers.push(written(&pool, &table, number, then).await);
        }
        (answers, numbers(&pool, &table).await)
    });

    assert!(
        matches!(
            answers.as_slice(),
            [
                Ok(()),
                Err(NotCommitted::Never(Fault::Failed { sqlstate: Some(divided), said: _ })),
                Err(NotCommitted::Never(Fault::Failed { sqlstate: Some(held), said: _ })),
                Err(NotCommitted::Never(Fault::Failed { sqlstate: None, said: _ })),
            ] if divided == "22012" && held == "23505"
        ),
        "{answers:?}"
    );
    assert_eq!(kept, [1]);
}

/// Nothing is kept of a call whose `BEGIN` the database refuses, though the statements after it went with it and run all the same: each that writes is refused too.
///
/// Scenario: a pool reaches the database through a relay that changes the word `BEGIN`, so that the database refuses it; a write commits two numbers into a table in one call, and another sends a third. The numbers of the table are then read, past the relay.
///
/// Expected behavior:
/// - the commit is `Never`, with the code `42601` of the `BEGIN` that is not one, and the other call is refused with it too;
/// - the table holds nothing.
#[test]
fn nothing_is_kept_of_a_call_whose_begin_is_refused() {
    let Some(tests) = database("nobegin") else {
        return;
    };
    let table = tests.schema.table("kept");
    let place = relayed(&tests, |_, piece| {
        if let Some(at) = piece.windows(6).position(|bytes| bytes == b"BEGIN ") {
            piece[at] = b'P';
        }
    });
    let inserts = [1, 2, 3].map(|number| format!("INSERT INTO {table} VALUES ({number})"));
    let [one, two, three] = inserts.each_ref().map(|text| plain(text));

    let (committed, sent, kept) = run(async {
        let (pool, through) = (Pool::new(&tests).unwrap(), Pool::new(&place).unwrap());
        said_to(&pool, &[&format!("CREATE TABLE {table} (k integer)")]).await;
        let writing = through.take().await.unwrap().write();
        let committed = writing.commit(&[one, two]).await.map(drop);
        let writing = through.take().await.unwrap().write();
        let sent = writing.send(&[three]).await.map(drop);
        (committed, sent, numbers(&pool, &table).await)
    });

    for refused in [committed, sent.map_err(NotCommitted::Never)] {
        assert!(
            matches!(
                &refused,
                Err(NotCommitted::Never(Fault::Failed { sqlstate: Some(sqlstate), said: _ })) if sqlstate == "42601"
            ),
            "{refused:?}"
        );
    }
    assert_eq!(kept, []);
}

/// A commit in whose call the database ends the session is not settled: the database's last word says that the session ended, and not what became of the transaction.
///
/// Scenario: a write of a number is committed after a statement that raises an error with each of the codes `08006`, `57P01` and `57P02`, which say that a session is lost, and after one that has the database end the session that asks it.
///
/// Expected behavior:
/// - each is `Unsettled`, and `Unreachable`, with the code raised, and with `57P01` where the database ended the session.
#[test]
fn a_commit_on_which_the_session_ends_is_not_settled() {
    let Some(tests) = database("sessionended") else {
        return;
    };
    let table = tests.schema.table("kept");
    let codes = ["08006", "57P01", "57P02"];
    let raised = codes.map(|code| {
        format!("DO $$ BEGIN RAISE EXCEPTION 'ended' USING ERRCODE = '{code}'; END $$")
    });
    let ended = "SELECT pg_catalog.pg_terminate_backend(pg_catalog.pg_backend_pid())".to_owned();

    let answers = run(async {
        let pool = Pool::new(&tests).unwrap();
        said_to(&pool, &[&format!("CREATE TABLE {table} (k integer)")]).await;
        let mut answers = Vec::new();
        for then in raised.iter().chain([&ended]) {
            answers.push(written(&pool, &table, 1, then).await);
        }
        answers
    });

    assert_eq!(answers.len(), 4);
    for (answer, code) in answers.into_iter().zip(codes.into_iter().chain(["57P01"])) {
        assert!(
            matches!(
                &answer,
                Err(NotCommitted::Unsettled(Fault::Unreachable { sqlstate: Some(sqlstate), said: _ })) if sqlstate == code
            ),
            "{answer:?}"
        );
    }
}

/// A commit whose answer is lost, or cannot be read, is not settled, whether or not the database made it: the answer is the same, and only what is kept tells.
///
/// Scenario: a write of a number is committed over a listener that loses the connection before it passes `COMMIT` on, 1, and over one that loses it once the database has answered it, 2; then over a relay that changes the kind of the database's answer to one that the driver does not expect there, 3, and to one that it does not know, 4. The numbers of the table are then read.
///
/// Expected behavior:
/// - each is `Unsettled`: the first two and the last are `Unreachable`, with no code, and the third is `Failed` with none;
/// - the table holds 2, 3 and 4.
#[test]
fn a_commit_whose_answer_does_not_come_is_not_settled_made_or_not() {
    let Some(tests) = database("noanswer") else {
        return;
    };
    let table = tests.schema.table("kept");
    let retold = |kind: u8| {
        relayed(&tests, move |way, piece| {
            let made = piece.windows(MADE.len()).position(|bytes| bytes == MADE);
            if let (Way::Answered, Some(at)) = (way, made) {
                piece[at] = kind;
            }
        })
    };

    let (answers, kept) = run(async {
        let pool = Pool::new(&tests).unwrap();
        said_to(&pool, &[&format!("CREATE TABLE {table} (k integer)")]).await;
        let mut answers = Vec::new();
        for (number, place) in [
            (1, losing(&tests, Lost::BeforeTheCommit, 1).await),
            (2, losing(&tests, Lost::AfterTheCommit, 1).await),
            (3, retold(b'G')),
            (4, retold(b'?')),
        ] {
            let through = Pool::new(&place).unwrap();
            answers.push(written(&through, &table, number, "SELECT 1").await);
        }
        (answers, numbers(&pool, &table).await)
    });

    assert!(
        matches!(
            answers.as_slice(),
            [
                Err(NotCommitted::Unsettled(Fault::Unreachable {
                    sqlstate: None,
                    said: _
                })),
                Err(NotCommitted::Unsettled(Fault::Unreachable {
                    sqlstate: None,
                    said: _
                })),
                Err(NotCommitted::Unsettled(Fault::Failed {
                    sqlstate: None,
                    said: _
                })),
                Err(NotCommitted::Unsettled(Fault::Unreachable {
                    sqlstate: None,
                    said: _
                })),
            ]
        ),
        "{answers:?}"
    );
    assert_eq!(kept, [2, 3, 4]);
}

/// A commit that the database is still making as the limit passes is not settled, and is made after its answer: the database's own limits end no commit that has begun.
///
/// Scenario: a table has a check of its own that waits, as a transaction that wrote to it commits, for a lock that another transaction holds, whose limit is four seconds. A write of the number 1 is committed on a pool whose limit is one second; the numbers of the table are read; the lock is let go, and the table is locked whole, which waits for the write to end; and the numbers are read again.
///
/// Expected behavior:
/// - the commit is `Unsettled`, and `Waited`;
/// - the table is read as empty after that answer, and as holding 1 once the write has ended.
#[test]
fn a_commit_past_the_limit_is_not_settled_and_may_be_made_after() {
    let Some(mut tests) = database("late") else {
        return;
    };
    tests.limit = Duration::from_secs(4);
    let (table, gate) = (tests.schema.table("kept"), tests.schema.table("gate"));
    let checked = tests.schema.table("checked()");
    let mut hurried = (*tests).clone();
    hurried.limit = Duration::from_secs(1);

    let (answer, before, after) = run(async {
        let pool = Pool::new(&tests).unwrap();
        said_to(
            &pool,
            &[
                &format!("CREATE TABLE {table} (k integer)"),
                &format!("CREATE TABLE {gate} (k integer)"),
                &format!(
                    "CREATE FUNCTION {checked} RETURNS trigger LANGUAGE plpgsql AS \
                     $$ BEGIN LOCK TABLE {gate} IN SHARE MODE; RETURN NULL; END $$"
                ),
                &format!(
                    "CREATE CONSTRAINT TRIGGER checked AFTER INSERT ON {table} \
                     DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION {checked}"
                ),
            ],
        )
        .await;
        let holder = pool.take().await.unwrap().write();
        let locking = format!("LOCK TABLE {gate}");
        let (holder, _) = holder.send(&[plain(&locking)]).await.unwrap();
        let answer = written(&Pool::new(&hurried).unwrap(), &table, 1, "SELECT 1").await;
        let before = numbers(&pool, &table).await;
        holder.rollback().await.unwrap();
        said_to(&pool, &[&format!("LOCK TABLE {table}")]).await;
        (answer, before, numbers(&pool, &table).await)
    });

    assert_eq!(answer, Err(NotCommitted::Unsettled(Fault::Waited)));
    assert_eq!(before, []);
    assert_eq!(after, [1]);
}

/// A commit past its limit of which a statement was not sent is never made: nothing after that statement was sent, `COMMIT` among it.
///
/// Scenario: a pool whose limit is short reaches the database through a relay that keeps back every answer from when a transaction is begun; a write commits a statement, and then a text that holds a NUL, which the driver cannot send, bounded by three seconds of the test's own.
///
/// Expected behavior:
/// - the commit ends within the test's bound, `Never`, and `Waited`.
#[test]
fn a_commit_past_the_limit_of_which_a_statement_was_not_sent_is_never_made() {
    let Some(mut tests) = database("halfsent") else {
        return;
    };
    tests.limit = HURRIED;
    let begun = AtomicBool::new(false);
    let (kept, blocked) = channel::<()>();
    let blocked = Mutex::new(blocked);
    let place = relayed(&tests, move |way, piece| match way {
        Way::Asked if piece.windows(6).any(|bytes| bytes == b"BEGIN ") => {
            begun.store(true, Ordering::SeqCst);
        }
        Way::Answered if begun.load(Ordering::SeqCst) => {
            let _ = blocked.lock().unwrap().recv();
        }
        Way::Asked | Way::Answered => {}
    });

    let answer = run(async {
        let writing = taken(&Pool::new(&place).unwrap()).await.write();
        let asked = [plain("SELECT 1"), plain("SELECT 'a\0b'")];
        let bound = Duration::from_secs(3);
        let answer = tokio::time::timeout(bound, writing.commit(&asked)).await;
        answer.map(|answer| answer.map(drop))
    });
    drop(kept);

    assert_eq!(answer, Ok(Err(NotCommitted::Never(Fault::Waited))));
}

/// A `COMMIT` that is a call's only statement is not settled where the database has ended the session before it: whether it went out, the driver does not say.
///
/// Scenario: a write sends a statement; the process that serves it is ended by `pg_terminate_backend` from another connection, which waits for it to end and then for a twentieth of a second, in which the driver may read the end; and the write is committed with no other statement.
///
/// Expected behavior:
/// - the process ended;
/// - the commit is `Unsettled`, and `Unreachable`: with no code where the driver read the end before the commit went out, since what the database said then goes to the connection's task, which the crate does not read, and the commit finds the connection closed; and with the database's code where it had not, since the end is then the commit's answer.
#[test]
fn a_commit_alone_on_a_connection_that_the_database_ended_is_not_settled() {
    let Some(tests) = database("commitalone") else {
        return;
    };

    let (ended, answer) = run(async {
        let pool = Pool::new(&tests).unwrap();
        let (held, serving) = process(pool.take().await.unwrap()).await;
        let (writing, _) = held.write().send(&[plain("SELECT 1")]).await.unwrap();
        let ending = format!("SELECT pg_catalog.pg_terminate_backend({serving}, 10000)");
        let ended: bool = row(&pool, &ending).await.get(0);
        said_to(&pool, &["SELECT pg_catalog.pg_sleep(0.05)"]).await;
        (ended, writing.commit(&[]).await.map(drop))
    });

    assert!(ended);
    assert!(
        matches!(
            answer,
            Err(NotCommitted::Unsettled(Fault::Unreachable {
                sqlstate: _,
                said: _
            }))
        ),
        "{answer:?}"
    );
}

/// Commits a write of `number` into `table` and then `then`, one statement, in one call on a connection of `pool`, and returns how the commit was answered.
async fn written(pool: &Pool, table: &str, number: i32, then: &str) -> Result<(), NotCommitted> {
    let insert = format!("INSERT INTO {table} VALUES ({number})");
    let writing = taken(pool).await.write();
    (writing.commit(&[plain(&insert), plain(then)]).await).map(drop)
}

/// Returns the numbers that `table` holds, in their order.
async fn numbers(pool: &Pool, table: &str) -> Vec<i32> {
    let reading = format!("SELECT coalesce(array_agg(k ORDER BY k), '{{}}') FROM {table}");
    row(pool, &reading).await.get(0)
}
