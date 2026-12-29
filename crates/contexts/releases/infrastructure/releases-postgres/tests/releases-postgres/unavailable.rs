// SPDX-License-Identifier: Apache-2.0
//! A call answers that it is unavailable where the database does not serve it for any cause but what the store holds: no connection within the pool's wait, no database to connect to, a password that cannot be read, a connection that cannot be verified, one that the driver cannot ask for, a deadlock, and each code that says another cause. A keep answers so too where the adapter refuses it itself: where the space's last number is the largest, after which there is none.

use std::net::TcpListener;
use std::num::{NonZeroU32, NonZeroUsize};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use kept_deployments::{KeptDeployments, LiveKept, NotKept, NotRead};
use kinegraph_releases_postgres::Tables;
use postgres::{Database, Encryption, Fault, Pool, Roots, Unverified};

use crate::answer::Answer;
use crate::answers::{answered, answers};
use crate::kept::{over, revision};
use crate::place::{both, database, plain, run, said_to};
use crate::store::{shop, store};
use crate::waiting::{standing, waited_on};

/// What a space in which nothing was kept has live.
const NOTHING: LiveKept = LiveKept {
    last: None,
    revisions: Vec::new(),
};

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

        assert_eq!(answers(&tables).await, [Answer::Unavailable; 7]);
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

        assert_eq!(answers(&tables).await, [Answer::Unavailable; 7]);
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
                [Answer::Unavailable; 7],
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
/// Scenario: a transaction of another's holds the table of the live revisions whole; what is live is asked, which reads the table of the deployments and waits for the other; the transaction then asks for the table of the deployments whole, which the read holds; the read, which waits the longer, is ended by the database.
///
/// The case rests on two times. The read looks for a deadlock once, five seconds after it begins to wait, by a setting of its connection that the case makes before it, so the transaction has those five to ask for its second table; and the transaction waits ten for that table, as [`standing`] gives it, so it is there when the read looks.
///
/// Expected behavior:
/// - the read answers that it is unavailable, and the transaction is given the table;
/// - asked again after it, what is live is answered.
#[test]
fn a_read_ended_as_a_deadlock_is_unavailable() {
    let Some(mut place) = database("deadlock") else {
        return;
    };
    place.connections = NonZeroUsize::MIN;
    run(async {
        let (pool, tables) = store(&place).await;
        said_to(&pool, &["SET deadlock_timeout = '5s'"]).await;
        let lock = |table| format!("LOCK TABLE {}", place.schema.table(table));
        let other = Pool::new(&place).unwrap();
        let holder = standing(&other, &[&lock("releases_live")]).await;

        let space = shop();
        let (read, given) = both(
            Box::pin(tables.live(&space)),
            Box::pin(async {
                let holder = waited_on(holder, 1).await;
                let text = lock("releases_deployments");
                holder.commit(&[plain(&text)]).await.map(|_| ())
            }),
        )
        .await;

        assert_eq!((read, given), (Err(NotRead::Unavailable), Ok(())));
        assert_eq!(tables.live(&space).await, Ok(NOTHING));
    });
}

/// Each code of the database's is answered as the word that says its cause: that what is kept cannot be read where the code says that the store's own structure is gone or damaged, and that it is unavailable for every other.
///
/// Scenario: another tool puts in the place of the table of the live revisions a view that raises an error with a code, for each of: a table, a column, a function and a schema that are not there (`42P01`, `42703`, `42883`, `3F000`), a damaged page of a table and of an index (`XX001`, `XX002`); and a privilege that is lacked (`42501`), a lock that is not to be had (`55P03`), a deadlock (`40P01`), a statement that was cancelled (`57014`), a full disk (`53100`), too many connections (`53300`), a server that is starting (`57P03`), a session that was ended (`57P01`), a file that the system fails (`58030`) and the database's own failure (`XX000`). The live revision of `orders` is asked under each.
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
        let (live, raising) = (
            place.schema.table("releases_live"),
            place.schema.table("raising"),
        );
        let raises = |code: &str| {
            format!(
                "CREATE OR REPLACE FUNCTION {raising}() \
                 RETURNS TABLE (space text, workflow text, digest text) LANGUAGE plpgsql \
                 AS $$ BEGIN RAISE EXCEPTION 'raised' USING ERRCODE = '{code}'; END $$"
            )
        };
        said_to(
            &pool,
            &[
                &format!("DROP TABLE {live}"),
                &raises("XX000"),
                &format!("CREATE VIEW {live} AS SELECT * FROM {raising}()"),
            ],
        )
        .await;
        let orders = revision("orders", 1, "", &[]).workflow;
        let mut read = Vec::new();
        for code in gone.iter().chain(&other) {
            said_to(&pool, &[&raises(code)]).await;
            read.push((*code, answered(tables.live_of(&shop(), &orders).await)));
        }

        let expected: Vec<_> = (gone.iter().map(|code| (*code, Answer::Unreadable)))
            .chain(other.iter().map(|code| (*code, Answer::Unavailable)))
            .collect();
        assert_eq!(read, expected);
    });
}

/// A keep over a space whose last number is 2³² − 1, after which there is none, is unavailable and keeps nothing, and what is live reads that number.
///
/// Scenario: another tool keeps in `shop` a deployment numbered 2³² − 1, which the tables admit; the adapter is asked what is live, to keep a deployment over that number, and what is live again; and to keep one over 1.
///
/// Expected behavior:
/// - what is live has 2³² − 1 as its last number, and no live revision, before the keep and after it;
/// - the keep over the last number is unavailable;
/// - the keep over 1 has moved.
#[test]
fn a_keep_over_the_largest_number_is_unavailable_and_keeps_nothing() {
    let Some(place) = database("largest") else {
        return;
    };
    run(async {
        let (pool, tables) = store(&place).await;
        let deployments = place.schema.table("releases_deployments");
        said_to(
            &pool,
            &[&format!(
                "INSERT INTO {deployments} VALUES ('shop', 4294967295)"
            )],
        )
        .await;
        let space = shop();
        let made = revision("orders", 1, "{}", &[]);
        let standing = Ok(LiveKept {
            last: NonZeroU32::new(u32::MAX),
            revisions: Vec::new(),
        });

        assert_eq!(tables.live(&space).await, standing);
        assert_eq!(
            tables.keep(&space, &over(u32::MAX, &[&made])).await,
            Err(NotKept::Unavailable)
        );
        assert_eq!(tables.live(&space).await, standing);
        assert_eq!(
            tables.keep(&space, &over(1, &[&made])).await,
            Err(NotKept::Moved)
        );
    });
}
