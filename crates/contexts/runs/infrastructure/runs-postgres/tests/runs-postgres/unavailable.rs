// SPDX-License-Identifier: Apache-2.0
//! A call answers that it is unavailable where the database does not serve it for any cause but what the store holds: no connection within the pool's wait, no database to connect to, a password that cannot be read, a connection that cannot be verified, one that the driver cannot ask for, a deadlock, and each code that says another cause. A start and a write answer so too where the adapter refuses them itself, for a number past 2⁶³ − 1, and a start where its run's id is kept already in its space, or where its key was not written and names no run.

use std::net::TcpListener;
use std::num::{NonZeroU64, NonZeroUsize};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use kept_runs::{Keep, KeptParts, KeptRuns, NotKept, NotRead};
use kinegraph_runs_postgres::Tables;
use postgres::{Database, Encryption, Fault, Pool, Roots, Unverified};

use crate::answer::Answer;
use crate::answers::{answered, answers};
use crate::made::{key, numbered, orders, part, shop, start, write};
use crate::place::{both, database, plain, run, said_to};
use crate::store::{as_started, passed_over, planted, run_of, store, texts};
use crate::waiting::{standing, waited_on};

/// Each call that has no connection within the pool's wait answers that it is unavailable.
///
/// Scenario: an adapter over a pool that waits 50 milliseconds for a connection, and whose port is a listener that never answers one, is asked each call of both ports.
///
/// Expected behavior:
/// - each answers that it is unavailable.
#[test]
fn each_call_that_waits_past_the_pool_s_time_is_unavailable() {
    let Some(mut place) = database("waited") else {
        return;
    };
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    place.host = "127.0.0.1".to_owned();
    place.port = silent.local_addr().unwrap().port();
    place.wait = Duration::from_millis(50);
    run(async {
        let tables = Tables::new(Arc::new(Pool::new(&place).unwrap()));

        assert_eq!(answers(&tables).await, [Answer::Unavailable; 6]);
    });
    drop(silent);
}

/// Each call that finds no database answers that it is unavailable.
///
/// Scenario: an adapter over a pool whose port no program listens on is asked each call of both ports.
///
/// Expected behavior:
/// - each answers that it is unavailable.
#[test]
fn each_call_with_no_database_to_reach_is_unavailable() {
    let Some(mut place) = database("unreached") else {
        return;
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    place.host = "127.0.0.1".to_owned();
    place.port = listener.local_addr().unwrap().port();
    drop(listener);
    run(async {
        let tables = Tables::new(Arc::new(Pool::new(&place).unwrap()));

        assert_eq!(answers(&tables).await, [Answer::Unavailable; 6]);
    });
}

/// Each call whose connection cannot be made, whatever keeps it from being made, answers that it is unavailable.
///
/// Scenario: an adapter is asked each call of both ports over the tests' database with one thing of it changed: its password's file is one that is not there; its connections are to be verified against the machine's certificates, and it offers no encryption; its user's name holds U+0000, which the driver cannot send. From each pool a connection is first taken, to see the fault that the calls meet.
///
/// Expected behavior:
/// - the faults are, in turn, the password's file that cannot be read, a connection that is not verified, and a failure with no code;
/// - each call answers that it is unavailable, over each.
#[test]
fn each_call_whose_connection_cannot_be_made_is_unavailable() {
    let Some(place) = database("unmade") else {
        return;
    };
    let given: Database = (*place).clone();
    let no_password = Database {
        password_file: Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("no-such-password")),
        ..given.clone()
    };
    let verified = Database {
        encryption: Encryption::Verified(Roots::Machine),
        ..given.clone()
    };
    let unsent = Database {
        user: "a\0b".to_owned(),
        ..given
    };
    run(async {
        let mut met = Vec::new();
        for database in [&no_password, &verified, &unsent] {
            let pool = Arc::new(Pool::new(database).unwrap());
            met.push(pool.take().await.err().unwrap());

            assert_eq!(
                answers(&Tables::new(pool)).await,
                [Answer::Unavailable; 6],
                "{met:?}"
            );
        }

        assert!(
            matches!(
                met.as_slice(),
                [
                    Fault::PasswordUnread { said: _ },
                    Fault::Unverified(Unverified::NoEncryption),
                    Fault::Failed {
                        sqlstate: None,
                        said: _
                    },
                ]
            ),
            "{met:?}"
        );
    });
}

/// A read that the database ends as a deadlock is unavailable, and is answered once the one that it met is gone.
///
/// Scenario: a transaction of another's holds the table of the parts whole; the record of `a` is asked for, which reads the table of the records and waits for the other; the transaction then asks for the table of the records whole, which the read holds; the read, which waits the longer, is ended by the database.
///
/// The case rests on two times. The read looks for a deadlock once, five seconds after it begins to wait, by a setting of its connection that the case makes before it, so the transaction has those five to ask for its second table; and the transaction waits ten for that table, as [`standing`] gives it, so it is there when the read looks.
///
/// Expected behavior:
/// - the read answers that it is unavailable, and the transaction is given the table;
/// - asked again after it, the record is answered as its start kept it.
#[test]
fn a_read_ended_as_a_deadlock_is_unavailable() {
    let Some(mut place) = database("deadlock") else {
        return;
    };
    place.connections = NonZeroUsize::MIN;
    run(async {
        let (pool, tables) = store(&place).await;
        let (space, a) = (shop(), run_of("a"));
        tables.start(&space, &start("a", None)).await.unwrap();
        said_to(&pool, &["SET deadlock_timeout = '5s'"]).await;
        let lock = |table| format!("LOCK TABLE {}", place.schema.table(table));
        let other = Pool::new(&place).unwrap();
        let holder = standing(&other, &[&lock("runs_parts")]).await;

        let (read, given) = both(
            Box::pin(tables.parts(&space, &a, None)),
            Box::pin(async {
                let holder = waited_on(holder, 1).await;
                let text = lock("runs_records");
                holder.commit(&[plain(&text)]).await.map(|_| ())
            }),
        )
        .await;

        assert_eq!((read, given), (Err(NotRead::Unavailable), Ok(())));
        let again = tables.parts(&space, &a, None).await;
        assert_eq!(again, Ok(Some(as_started())));
    });
}

/// Each code of the database's is answered as the word that says its cause: that what is kept cannot be read where the code says that the store's own structure is gone or damaged, and that it is unavailable for every other.
///
/// Scenario: another tool puts in the place of the table of the keys a view that raises an error with a code, for each of: a table, a column, a function and a schema that are not there (`42P01`, `42703`, `42883`, `3F000`), a damaged page of a table and of an index (`XX001`, `XX002`); and a privilege that is lacked (`42501`), a lock that is not to be had (`55P03`), a deadlock (`40P01`), a statement that was cancelled (`57014`), a full disk (`53100`), too many connections (`53300`), a server that is starting (`57P03`), a session that was ended (`57P01`), a file that the system fails (`58030`) and the database's own failure (`XX000`). The run that a key names is asked for under each.
///
/// Expected behavior:
/// - under each of the first six it cannot be read;
/// - under each other it is unavailable.
#[test]
fn each_code_is_answered_as_the_word_that_says_its_cause() {
    let Some(place) = database("codes") else {
        return;
    };
    let gone = ["42P01", "42703", "42883", "3F000", "XX001", "XX002"];
    let other = [
        "42501", "55P03", "40P01", "57014", "53100", "53300", "57P03", "57P01", "58030", "XX000",
    ];
    run(async {
        let (pool, tables) = store(&place).await;
        let raises = |code: &str| {
            format!(
                "CREATE OR REPLACE FUNCTION @raising() \
                 RETURNS TABLE (space text, workflow text, key_sha256 text, run text) \
                 LANGUAGE plpgsql \
                 AS $$ BEGIN RAISE EXCEPTION 'raised' USING ERRCODE = '{code}'; END $$"
            )
        };
        let texts = [
            "DROP TABLE @runs_keys",
            &raises("XX000"),
            "CREATE VIEW @runs_keys AS SELECT * FROM @raising()",
        ];
        planted(&place, &pool, &texts).await;
        let mut read = Vec::new();
        for code in gone.iter().chain(&other) {
            planted(&place, &pool, &[&raises(code)]).await;
            let named = tables.named(&shop(), &orders(), &key("order-42")).await;
            read.push((*code, answered(named)));
        }

        let expected: Vec<_> = (gone.iter().map(|code| (*code, Answer::Unreadable)))
            .chain(other.iter().map(|code| (*code, Answer::Unavailable)))
            .collect();
        assert_eq!(read, expected);
    });
}

/// A number past 2⁶³ − 1 is unavailable and keeps nothing, and an `after` past it holds no part.
///
/// Scenario: the run `a` is kept; the adapter is asked to keep a start of `b` with a key whose first write is numbered 2⁶⁴ − 1, and one of `c` whose part is changed at 2⁶⁴ − 1; to write `a` numbered 2⁶⁴ − 1, and numbered 2 with a part changed at 2⁶⁴ − 1; and the record of `a` after 2⁶⁴ − 1, and whole.
///
/// Expected behavior:
/// - each start and each write answers that it is unavailable;
/// - the record of `a` after 2⁶⁴ − 1 holds its number and no part, and whole it is as its start kept it; `b` and `c` are not kept, and `b`'s key names no run.
#[test]
fn a_number_past_what_a_bigint_holds_is_unavailable_and_keeps_nothing() {
    let Some(place) = database("past") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let (space, a) = (shop(), run_of("a"));
        tables.start(&space, &start("a", None)).await.unwrap();
        let past = part("tokens", "t", "0", u64::MAX);
        let mut numbered_past = start("b", Some("order-43"));
        numbered_past.record.number = NonZeroU64::MAX;
        let mut changed_past = start("c", None);
        changed_past.record.parts.push(past.clone());
        let mut written_past = write(2, vec![]);
        written_past.number = NonZeroU64::MAX;

        let kept = [
            tables.start(&space, &numbered_past).await.map(|_| ()),
            tables.start(&space, &changed_past).await.map(|_| ()),
            tables.write(&space, &a, &written_past).await,
            tables.write(&space, &a, &write(2, vec![past])).await,
        ];

        assert_eq!(kept, [Err(NotKept::Unavailable); 4]);
        assert_eq!(
            [
                tables.parts(&space, &a, Some(NonZeroU64::MAX)).await,
                tables.parts(&space, &a, None).await,
                tables.parts(&space, &run_of("b"), None).await,
                tables.parts(&space, &run_of("c"), None).await,
            ],
            [
                Ok(Some(KeptParts {
                    number: numbered(1),
                    parts: Vec::new()
                })),
                Ok(Some(as_started())),
                Ok(None),
                Ok(None),
            ]
        );
        assert_eq!(
            tables.named(&space, &orders(), &key("order-43")).await,
            Ok(None)
        );
    });
}

/// A start whose run's id is kept already in its space is unavailable and keeps nothing; one whose key names a run is answered with it all the same.
///
/// Scenario: the run `a` is kept with the key `order-42`; the adapter is asked to keep a start of `a` again, with the key `order-43`, and a start of `a` again with the key `order-42`; then the run that `order-43` names, and the record of `a`.
///
/// Expected behavior:
/// - the first answers that it is unavailable, and `order-43` names no run;
/// - the second is answered with `a`, as a start whose key names a run is;
/// - the record of `a` is as its start kept it.
#[test]
fn a_start_whose_run_is_kept_already_is_unavailable_and_keeps_nothing() {
    let Some(place) = database("kept_already") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let (space, a) = (shop(), run_of("a"));
        let keyed = |key| start("a", Some(key));
        tables.start(&space, &keyed("order-42")).await.unwrap();

        assert_eq!(
            (
                tables.start(&space, &keyed("order-43")).await,
                tables.named(&space, &orders(), &key("order-43")).await,
                tables.start(&space, &keyed("order-42")).await,
                tables.parts(&space, &a, None).await,
            ),
            (
                Err(NotKept::Unavailable),
                Ok(None),
                Ok(Keep::Named(a)),
                Ok(Some(as_started())),
            )
        );
    });
}

/// A start whose key was not written, and names no run, is unavailable and keeps nothing: it is never kept with no key, by which a second start with that key would make a second run.
///
/// Scenario: another tool makes the table of the keys pass over each row that is inserted into it; the adapter is asked to keep a start of `a` with the key `order-42`; then the runs of each row of the tables of the records, the keys and the starts are read.
///
/// Expected behavior:
/// - the start answers that it is unavailable;
/// - none of the three tables holds a row.
#[test]
fn a_start_whose_key_was_not_written_and_names_no_run_is_unavailable_and_keeps_nothing() {
    let Some(place) = database("passed_over") else {
        return;
    };
    run(async {
        let (pool, tables) = store(&place).await;
        passed_over(&place, &pool, "runs_keys").await;

        let kept = tables.start(&shop(), &start("a", Some("order-42"))).await;

        let held = texts(
            &place,
            &pool,
            "SELECT run FROM @runs_records UNION ALL SELECT run FROM @runs_keys \
             UNION ALL SELECT run FROM @runs_started",
        )
        .await;
        assert_eq!((kept, held), (Err(NotKept::Unavailable), Vec::new()));
    });
}
