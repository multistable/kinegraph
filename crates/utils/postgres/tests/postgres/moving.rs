// SPDX-License-Identifier: Apache-2.0
//! A store's version is the count of moves applied to it: each move is made whole, in order, once, by one of two movers at once; one that is refused or stopped leaves a version from which the next goes on; and a version past the moves given is refused.

use std::num::NonZeroUsize;

use kinegraph_postgres::{Database, Fault, Found, Moved, Pool, Schema, Transaction, forward};

use crate::place::{both, database, moving, plain, run, said_to, stands};

/// The moves of these tests over `schema`: each makes one table, so that a move made twice is refused.
fn moves(schema: &Schema) -> [String; 3] {
    ["one", "two", "three"].map(|table| format!("CREATE TABLE {} (a integer)", schema.table(table)))
}

/// Returns the names of the tables of `schema`, in order.
async fn tables(pool: &Pool, schema: &Schema) -> Vec<String> {
    let name = schema.name();
    let (_, answers) = pool
        .take()
        .await
        .unwrap()
        .read()
        .commit(&[kinegraph_postgres::Statement {
            text: "SELECT tablename::text FROM pg_catalog.pg_tables WHERE schemaname = $1 ORDER BY tablename",
            parameters: &[(&name, kinegraph_postgres::Type::TEXT)],
        }])
        .await
        .unwrap();
    answers[0].iter().map(|row| row.get(0)).collect()
}

/// Returns `moves` as the texts that `forward` is given.
fn texts(moves: &[String]) -> Vec<&str> {
    moves.iter().map(String::as_str).collect()
}

/// Each move is made in order, and the version is then their count; a store at that count is left as it is.
///
/// Scenario: an empty schema is moved forward by the three moves, then again by the same three, and what stands is read.
///
/// Expected behavior:
/// - the first finds 0 and leaves 3, and the second finds 3 and leaves 3;
/// - a store stands, at 3;
/// - the schema holds the three tables and the table of the version.
#[test]
fn each_move_is_made_in_order_and_the_version_is_their_count() {
    let Some(tests) = database("inorder") else {
        return;
    };
    let schema = &tests.schema;
    let list = moves(schema);

    let (first, second, stands, held) = run(async {
        let pool = Pool::new(&tests).unwrap();
        let first = moving(&pool, schema, &texts(&list)).await;
        let second = moving(&pool, schema, &texts(&list)).await;
        let stands = stands(&pool, schema).await;
        (first, second, stands, tables(&pool, schema).await)
    });

    assert_eq!(first, Ok(Moved { found: 0, left: 3 }));
    assert_eq!(second, Ok(Moved { found: 3, left: 3 }));
    assert_eq!(stands, Ok(Found::Store { version: 3 }));
    assert_eq!(held, ["one", "store_version", "three", "two"]);
}

/// A store goes on from its version: only the moves past it are made.
///
/// Scenario: an empty schema is moved forward by the first move alone, then by all three.
///
/// Expected behavior:
/// - the first leaves 1;
/// - the second finds 1 and leaves 3, so the first move is not made again (it would be refused).
#[test]
fn a_store_goes_on_from_its_version() {
    let Some(tests) = database("goeson") else {
        return;
    };
    let schema = &tests.schema;
    let list = moves(schema);

    let (first, all) = run(async {
        let pool = Pool::new(&tests).unwrap();
        let first = moving(&pool, schema, &texts(&list[..1])).await;
        (first, moving(&pool, schema, &texts(&list)).await)
    });

    assert_eq!(first, Ok(Moved { found: 0, left: 1 }));
    assert_eq!(all, Ok(Moved { found: 1, left: 3 }));
}

/// A move that the database refuses at any of its statements is made not at all: it is unmoved at the version before it, nothing of it stays, and the next list goes on from that version.
///
/// Scenario: a schema is moved by the first move; then, for each of the three statements of a second move that makes three tables, that statement is put in place by one that raises an error, and the two moves are given; then the second move, whole, is given.
///
/// Expected behavior:
/// - each is `Unmoved` at 1, with the raised error's code, `P0001`, and its words;
/// - after each, the store is at 1, and the schema holds `one` and the table of the version alone;
/// - the whole second move then finds 1 and leaves 2.
#[test]
fn a_move_refused_at_each_of_its_statements_is_made_not_at_all() {
    let Some(tests) = database("refusedmove") else {
        return;
    };
    let schema = &tests.schema;
    let one = &moves(schema)[0];
    let made =
        ["a", "b", "c"].map(|table| format!("CREATE TABLE {} (a integer)", schema.table(table)));
    let raise = "DO $$ BEGIN RAISE EXCEPTION 'stopped'; END $$".to_owned();

    let (refused, whole) = run(async {
        let pool = Pool::new(&tests).unwrap();
        moving(&pool, schema, &[one]).await.unwrap();
        let mut refused = Vec::new();
        for stop in 0..made.len() {
            let mut second = made.clone();
            second[stop].clone_from(&raise);
            let moved = moving(&pool, schema, &[one, &second.join("; ")]).await;
            let stands = stands(&pool, schema).await;
            refused.push((moved, stands, tables(&pool, schema).await));
        }
        (
            refused,
            moving(&pool, schema, &[one, &made.join("; ")]).await,
        )
    });

    for (moved, stands, held) in refused {
        assert_eq!(
            moved,
            Err(Fault::Unmoved {
                at: 1,
                sqlstate: "P0001".to_owned(),
                said: "stopped".to_owned()
            })
        );
        assert_eq!(stands, Ok(Found::Store { version: 1 }));
        assert_eq!(held, ["one", "store_version"]);
    }
    assert_eq!(whole, Ok(Moved { found: 1, left: 2 }));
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
    let list = moves(schema);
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
        moving(&pool, schema, &texts(&list[..1])).await.unwrap();
        let (_, read) = pool
            .take()
            .await
            .unwrap()
            .read()
            .commit(&[kinegraph_postgres::Statement {
                text: "SELECT column_name::text, data_type::text FROM information_schema.columns WHERE table_schema = $1 AND table_name = 'store_version' ORDER BY ordinal_position",
                parameters: &[(&name, kinegraph_postgres::Type::TEXT)],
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
            answers.push(answer.map_err(|fault| {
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

/// A move whose text the driver cannot send is made not at all: nothing after it is sent, the step of the version and the commit among them, and it is `Failed` with no code.
///
/// Scenario: a schema is moved by the first move; it is then moved by the first and a second whose text holds a NUL.
///
/// Expected behavior:
/// - the second is `Failed`, with no code;
/// - the store stays at 1, and the schema holds `one` and the table of the version alone.
#[test]
fn a_move_whose_text_cannot_be_sent_is_made_not_at_all() {
    let Some(tests) = database("unsentmove") else {
        return;
    };
    let schema = &tests.schema;
    let list = moves(schema);
    let unsendable = format!("CREATE TABLE {} (a integer)\0", schema.table("two"));

    let (moved, stood, held) = run(async {
        let pool = Pool::new(&tests).unwrap();
        moving(&pool, schema, &texts(&list[..1])).await.unwrap();
        let moved = moving(&pool, schema, &[&list[0], &unsendable]).await;
        let stood = stands(&pool, schema).await;
        (moved, stood, tables(&pool, schema).await)
    });

    assert!(
        matches!(
            moved,
            Err(Fault::Failed {
                sqlstate: None,
                said: _
            })
        ),
        "{moved:?}"
    );
    assert_eq!(stood, Ok(Found::Store { version: 1 }));
    assert_eq!(held, ["one", "store_version"]);
}

/// A mover that is stopped in the middle of a move, at any of its statements or before its version's step, leaves the store at the version before the move, and the next goes on from it.
///
/// Scenario: a schema is moved by a first move that makes a table `gate`; for each place in a second move of three statements, before each and after the last, a statement that locks `gate` is put there; another connection locks `gate` and holds it, and the two moves are given, while that connection waits for the mover to wait on its lock and ends the mover's process; then the second move with no lock is given.
///
/// Expected behavior:
/// - each stopped mover is `Unreachable`;
/// - after each, the store is at 1, and the schema holds `gate` and the table of the version alone;
/// - the second move with no lock then finds 1 and leaves 2.
#[test]
fn a_mover_stopped_at_each_of_its_statements_leaves_a_version_from_which_the_next_goes_on() {
    let Some(mut tests) = database("stopped") else {
        return;
    };
    tests.connections = NonZeroUsize::new(3).unwrap();
    let schema = &tests.schema;
    let gate = schema.table("gate");
    let first = format!("CREATE TABLE {gate} (a integer)");
    let made =
        ["a", "b", "c"].map(|table| format!("CREATE TABLE {} (a integer)", schema.table(table)));

    let (stopped, whole) = run(async {
        let pool = Pool::new(&tests).unwrap();
        moving(&pool, schema, &[&first]).await.unwrap();
        let mut stopped = Vec::new();
        for place in 0..=made.len() {
            let mut second: Vec<String> = made.to_vec();
            second.insert(place, format!("LOCK TABLE {gate}"));
            let second = second.join("; ");
            let (lock, _) = pool
                .take()
                .await
                .unwrap()
                .write()
                .send(&[plain(&format!("LOCK TABLE {gate}"))])
                .await
                .unwrap();
            let (moved, ended) = both(
                moving(&pool, schema, &[&first, &second]),
                ending_the_waiter(lock, &gate),
            )
            .await;
            assert!(ended);
            let stands = stands(&pool, schema).await;
            stopped.push((moved, stands, tables(&pool, schema).await));
        }
        (
            stopped,
            moving(&pool, schema, &[&first, &made.join("; ")]).await,
        )
    });

    for (moved, stands, held) in stopped {
        assert!(
            matches!(moved, Err(Fault::Unreachable { said: _ })),
            "{moved:?}"
        );
        assert_eq!(stands, Ok(Found::Store { version: 1 }));
        assert_eq!(held, ["gate", "store_version"]);
    }
    assert_eq!(whole, Ok(Moved { found: 1, left: 2 }));
}

/// Waits in `lock`, which holds `gate` locked, within ten seconds, for another process to wait on that lock, ends that process, waiting for it to end, rolls `lock` back, and returns whether the process ended.
async fn ending_the_waiter(lock: Transaction, gate: &str) -> bool {
    let waiting =
        format!("pg_catalog.pg_locks WHERE relation = '{gate}'::regclass AND NOT granted");
    let (lock, answers) = lock
        .send(&[
            plain("SET LOCAL statement_timeout = '10s'"),
            plain(&format!(
                "DO $$ BEGIN WHILE NOT EXISTS (SELECT FROM {waiting}) LOOP PERFORM pg_catalog.pg_sleep(0.01); END LOOP; END $$"
            )),
            plain(&format!(
                "SELECT pg_catalog.pg_terminate_backend(pid, 10000) FROM {waiting}"
            )),
        ])
        .await
        .unwrap();
    lock.rollback().await.unwrap();
    !answers[2].is_empty() && answers[2].iter().all(|row| row.get(0))
}

/// A version past the moves given, which a later list wrote, is refused, and the store is left as it is.
///
/// Scenario: an empty schema is moved forward by the three moves, then by the first two alone.
///
/// Expected behavior:
/// - the second is `Newer`, found 3 against 2 moves;
/// - the store stays at 3.
#[test]
fn a_version_past_the_moves_given_is_refused_and_left() {
    let Some(tests) = database("newer") else {
        return;
    };
    let schema = &tests.schema;
    let list = moves(schema);

    let (newer, stands) = run(async {
        let pool = Pool::new(&tests).unwrap();
        moving(&pool, schema, &texts(&list)).await.unwrap();
        let newer = moving(&pool, schema, &texts(&list[..2])).await;
        (newer, stands(&pool, schema).await)
    });

    assert_eq!(newer, Err(Fault::Newer { found: 3, moves: 2 }));
    assert_eq!(stands, Ok(Found::Store { version: 3 }));
}

/// Two that move one store at once make each move once: the second waits for the first's lock, and goes on from the version that the first left.
///
/// Scenario: a schema is moved by the first move; a connection of a pool of its own locks the table of the version and holds it; two movers, each on a connection of its own, are given the three moves at once, and the holder waits, within ten seconds, until both wait on it, the second through the first, and then lets the table go.
///
/// Expected behavior:
/// - both leave 3, and the one that moved first found 1;
/// - the store is at 3, and the schema holds the three tables and the table of the version.
#[test]
fn two_that_move_one_store_at_once_make_each_move_once() {
    let Some(mut tests) = database("racing") else {
        return;
    };
    tests.connections = NonZeroUsize::new(3).unwrap();
    let schema = &tests.schema;
    let list = moves(schema);
    let version = schema.table("store_version");

    let (first, second, stands, held) = run(async {
        let pool = Pool::new(&tests).unwrap();
        let holder = Pool::new(&Database {
            connections: NonZeroUsize::MIN,
            ..tests.clone()
        })
        .unwrap();
        moving(&pool, schema, &texts(&list[..1])).await.unwrap();
        let (one, other) = (pool.take().await.unwrap(), pool.take().await.unwrap());
        let blocked = "SELECT count(*) FROM pg_catalog.pg_stat_activity AS a WHERE pg_catalog.pg_backend_pid() = ANY (pg_catalog.pg_blocking_pids(a.pid)) OR EXISTS (SELECT FROM pg_catalog.pg_stat_activity AS b WHERE pg_catalog.pg_backend_pid() = ANY (pg_catalog.pg_blocking_pids(b.pid)) AND b.pid = ANY (pg_catalog.pg_blocking_pids(a.pid)))";
        let (lock, _) = holder
            .take()
            .await
            .unwrap()
            .write()
            .send(&[plain(&format!("LOCK TABLE {version}"))])
            .await
            .unwrap();
        let letting_go = async {
            let (lock, _) = lock
                .send(&[
                    plain("SET LOCAL statement_timeout = '10s'"),
                    plain(&format!(
                        "DO $$ BEGIN WHILE ({blocked}) < 2 LOOP PERFORM pg_catalog.pg_sleep(0.01); END LOOP; END $$"
                    )),
                ])
                .await
                .unwrap();
            lock.rollback().await.unwrap();
        };
        let ((first, second), ()) = both(
            both(
                Box::pin(forward(one, schema, &texts(&list))),
                Box::pin(forward(other, schema, &texts(&list))),
            ),
            letting_go,
        )
        .await;
        let (first, second) = (
            first.map(|(_, moved)| moved),
            second.map(|(_, moved)| moved),
        );
        let stands = stands(&pool, schema).await;
        (first, second, stands, tables(&pool, schema).await)
    });

    let (first, second) = (first.unwrap(), second.unwrap());
    assert_eq!((first.left, second.left), (3, 3));
    assert_eq!(first.found.min(second.found), 1);
    assert_eq!(stands, Ok(Found::Store { version: 3 }));
    assert_eq!(held, ["one", "store_version", "three", "two"]);
}

/// A schema that holds tables and no version is no store: it is refused, and left as it is.
///
/// Scenario: a table is made in an empty schema; the schema is moved forward by the three moves, and what stands is read.
///
/// Expected behavior:
/// - the move is `NotAStore`, and what stands is `NotAStore`;
/// - the schema holds the table alone.
#[test]
fn a_schema_that_holds_tables_and_no_version_is_no_store_and_is_left() {
    let Some(tests) = database("notastore") else {
        return;
    };
    let schema = &tests.schema;
    let list = moves(schema);

    let (moved, stands, held) = run(async {
        let pool = Pool::new(&tests).unwrap();
        said_to(
            &pool,
            &[&format!(
                "CREATE TABLE {} (a integer)",
                schema.table("other")
            )],
        )
        .await;
        let moved = moving(&pool, schema, &texts(&list)).await;
        let stands = stands(&pool, schema).await;
        (moved, stands, tables(&pool, schema).await)
    });

    assert_eq!(moved, Err(Fault::NotAStore));
    assert_eq!(stands, Ok(Found::NotAStore));
    assert_eq!(held, ["other"]);
}

/// A table of the version that the database refuses to make is unmade, and nothing of it, or of the first move, is made.
///
/// Scenario: an empty schema is given a type named `store_version`, which is no relation, so the schema still holds nothing; it is moved forward by the three moves.
///
/// Expected behavior:
/// - the move is `Unmade`, with the code `42710` of a name that is taken;
/// - the schema holds no table.
#[test]
fn a_table_of_the_version_that_cannot_be_made_is_unmade() {
    let Some(tests) = database("unmade") else {
        return;
    };
    let schema = &tests.schema;
    let list = moves(schema);

    let (moved, held) = run(async {
        let pool = Pool::new(&tests).unwrap();
        said_to(
            &pool,
            &[&format!(
                "CREATE TYPE {} AS ENUM ('a')",
                schema.table("store_version")
            )],
        )
        .await;
        let moved = moving(&pool, schema, &texts(&list)).await;
        (moved, tables(&pool, schema).await)
    });

    assert!(
        matches!(&moved, Err(Fault::Unmade { sqlstate, said: _ }) if sqlstate == "42710"),
        "{moved:?}"
    );
    assert_eq!(held, Vec::<String>::new());
}
