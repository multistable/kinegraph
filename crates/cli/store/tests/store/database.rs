// SPDX-License-Identifier: Apache-2.0
//! `migrate` over a `postgres` store: made where the schema is not there or holds nothing, moved forward from the version that it is at, and refused with the command line's reason, over a real database (versions §3, command line §5).

use std::net::TcpListener;
use std::path::PathBuf;
use std::time::Duration;

use kinegraph_store::{StoreRefusal, migrate_database};
use output::{Migrated, MoveNotMade, StoreRefused, StoreUnreachable};
use postgres::{Database, Found, Pool, Schema};
use settings::{Encryption, Postgres};

use crate::place::{both, database, plain, row, run, said_to, stands};

/// Returns the settings of the store in the schema of `place`, which is not encrypted, as the tests' database offers no encryption.
pub(crate) fn store(place: &Database) -> Postgres {
    Postgres {
        user: place.user.clone(),
        host: place.host.clone(),
        port: place.port,
        database: place.name.clone(),
        encryption: Encryption::Disabled,
        password_file: None,
        schema: place.schema.name().to_owned(),
        pool: place.connections,
        timeout: place.limit,
    }
}

/// The moves of these tests over `schema`: each makes one table, so that a move made twice is refused.
pub(crate) fn moves(schema: &Schema) -> Vec<String> {
    ["one", "two"]
        .map(|table| format!("CREATE TABLE {} (id bigint)", schema.table(table)))
        .to_vec()
}

/// Returns the first of [`moves`], and after it `text`.
fn then(text: &str) -> impl FnOnce(&Schema) -> Vec<String> {
    let text = text.to_owned();
    move |schema| {
        let first = moves(schema).into_iter().take(1);
        first.chain([text.replace('@', schema.quoted())]).collect()
    }
}

/// Returns the refusal of a store of a build at 2 that a move from 1 left there, for what the database said.
fn not_moved(said: &str) -> StoreRefusal {
    StoreRefusal::Refused(StoreRefused::NotMoved {
        server_version: 2,
        store_version: 1,
        cause: MoveNotMade::Refused {
            said: said.to_owned(),
        },
    })
}

/// Returns `store_unreachable` with `why`, and `sqlstate` where there is one.
pub(crate) fn unreachable(why: &str, sqlstate: Option<&str>) -> StoreRefusal {
    StoreRefusal::Unreachable(StoreUnreachable {
        why: why.to_owned(),
        sqlstate: sqlstate.map(str::to_owned),
    })
}

/// A store that is not there is made at the count of the moves, the schema where the database has none of the name, and is found by the next, which leaves it; an older store goes on from its version (versions §3).
///
/// Scenario: a schema is dropped, and `migrate` is asked to make a store there by two moves, and asked again; then, of a schema that is there and holds nothing, by the first move, and then by both.
///
/// Expected behavior:
/// - the first says that no version was found, and that 2 was left; the second that 2 was found, and left;
/// - the third says that no version was found, and that 1 was left; the last that 1 was found, and 2 left;
/// - each store is at 2.
#[test]
fn a_postgres_store_is_made_where_none_is_and_goes_on_from_its_version() {
    let (Some(gone), Some(empty)) = (database("gone"), database("empty")) else {
        return;
    };
    run(async {
        let pool = Pool::new(&gone).unwrap();
        let schema = gone.schema.quoted();
        said_to(&pool, &[&format!("DROP SCHEMA {schema}")]).await;
        let first = |schema: &Schema| moves(schema).into_iter().take(1).collect();

        let migrated = [
            migrate_database(&store(&gone), moves).await,
            migrate_database(&store(&gone), moves).await,
            migrate_database(&store(&empty), first).await,
            migrate_database(&store(&empty), moves).await,
        ];

        let versions = [(None, 2), (Some(2), 2), (None, 1), (Some(1), 2)];
        assert_eq!(
            migrated,
            versions.map(|(found, left)| Ok(Migrated { left, found }))
        );
        for schema in [&gone.schema, &empty.schema] {
            assert_eq!(stands(&pool, schema).await, Ok(Found::Store { version: 2 }));
        }
    });
}

/// Two that move one store at once move it once, and only the one that made it says that no version was found (versions §3).
///
/// Scenario: two are asked at once, on one runtime, to make a store by two moves in a schema that holds nothing.
///
/// Expected behavior:
/// - each leaves the store at 2;
/// - one found no version, and the other the version that the first had left as it waited, 1 or 2.
#[test]
fn two_that_make_one_postgres_store_at_once_make_it_once() {
    let Some(place) = database("twice") else {
        return;
    };
    run(async {
        let store = store(&place);

        let (one, other) = both(
            migrate_database(&store, moves),
            migrate_database(&store, moves),
        )
        .await;

        let mut found = [one.unwrap(), other.unwrap()].map(|Migrated { left, found }| {
            assert_eq!(left, 2);
            found
        });
        found.sort_unstable();
        assert!(matches!(found, [None, Some(1 | 2)]), "{found:?}");
    });
}

/// A store that is newer than the moves, and a schema that holds a table and no store's version, are refused and left as they are (command line §5).
///
/// Scenario: a store made by two moves is asked to be moved by the first alone; and one in a schema that holds the table `other`, by both.
///
/// Expected behavior:
/// - the first is `version`, of a build at 1 and a store at 2, and stays at 2;
/// - the second is `not_a_store` with the schema, which holds its table and no other.
#[test]
fn a_newer_postgres_store_and_a_schema_that_is_no_store_are_refused_and_left() {
    let (Some(newer), Some(other)) = (database("newer"), database("other")) else {
        return;
    };
    run(async {
        let pool = Pool::new(&newer).unwrap();
        let table = other.schema.table("other");
        said_to(&pool, &[&format!("CREATE TABLE {table} (id bigint)")]).await;
        migrate_database(&store(&newer), moves).await.unwrap();

        let past = migrate_database(&store(&newer), |schema| {
            moves(schema).into_iter().take(1).collect()
        })
        .await;
        let no_store = migrate_database(&store(&other), moves).await;

        assert_eq!(
            past,
            Err(StoreRefusal::Refused(StoreRefused::Version {
                server_version: 1,
                store_version: Some(2),
            }))
        );
        assert_eq!(
            stands(&pool, &newer.schema).await,
            Ok(Found::Store { version: 2 })
        );
        assert_eq!(
            no_store,
            Err(StoreRefusal::Refused(StoreRefused::SchemaNotAStore {
                schema: other.schema.name().to_owned(),
            }))
        );
        let tables: i64 = row(
            &pool,
            &format!(
                "SELECT count(*) FROM pg_catalog.pg_tables WHERE schemaname = '{}'",
                other.schema.name()
            ),
        )
        .await
        .get(0);
        assert_eq!(tables, 1);
    });
}

/// A move that the database refuses is not made, and is refused by the row of command line §5 that its cause names; the store stays at the version before it, and the next `migrate` goes on from there.
///
/// Scenario: a store is moved by a first move, and by a second whose text makes the first's table again; then by one that takes a lock, at once or not at all, on the first's table, which another transaction holds; then by one that raises, in turn, the code of an ended deadlock, `40P01`, of a privilege that the user lacks, `42501`, of a database that is starting or stopping, `57P03`, and of a full disk, `53100`; and then by the two moves.
///
/// Expected behavior:
/// - the first is `not_moved`, with what the database said, of a build at 2 and a store at 1;
/// - the second is `in_use` with `55P03`, and the third `in_use` with `40P01`;
/// - the fourth is `not_admitted` with `42501`;
/// - the fifth is `store_unreachable` with the program's sentence and `57P03`, and the sixth with what the database said and `53100`;
/// - the last finds version 1, and leaves 2.
#[test]
fn a_move_of_a_postgres_store_that_is_not_made_is_refused_by_its_cause() {
    let Some(place) = database("unmoved") else {
        return;
    };
    run(async {
        let store = store(&place);
        let pool = Pool::new(&place).unwrap();
        let again = migrate_database(&store, then("CREATE TABLE @.one (id bigint)")).await;
        let lock = format!("LOCK TABLE {}", place.schema.table("one"));
        let writing = pool.take().await.unwrap().write();
        let (holder, _) = writing.send(&[plain(&lock)]).await.unwrap();
        let locked = migrate_database(&store, then("LOCK TABLE @.one NOWAIT")).await;
        drop(holder);
        let mut raised = Vec::new();
        for code in ["40P01", "42501", "57P03", "53100"] {
            let raising =
                format!("DO $$ BEGIN RAISE EXCEPTION 'raised' USING ERRCODE = '{code}'; END $$");
            raised.push(migrate_database(&store, then(&raising)).await);
        }
        let last = migrate_database(&store, moves).await;

        assert_eq!(again, Err(not_moved("relation \"one\" already exists")));
        let in_use = |sqlstate: &str| {
            Err(StoreRefusal::Refused(StoreRefused::DatabaseInUse {
                sqlstate: sqlstate.to_owned(),
            }))
        };
        assert_eq!(locked, in_use("55P03"));
        assert_eq!(
            raised,
            [
                in_use("40P01"),
                Err(StoreRefusal::Refused(StoreRefused::DatabaseNotAdmitted {
                    sqlstate: "42501".to_owned(),
                })),
                Err(unreachable(
                    "The database answers that it cannot serve for now.",
                    Some("57P03")
                )),
                Err(unreachable("raised", Some("53100"))),
            ]
        );
        assert_eq!(
            last,
            Ok(Migrated {
                left: 2,
                found: Some(1),
            })
        );
    });
}

/// A database that is reached and refuses the store is refused by what it answers: a connection that is not verified, a database and a user that it does not have, and a schema that it does not make (command line §5).
///
/// Scenario: the tests' database, which offers no encryption, is asked for a store whose connection is to be verified; then for one in a database `kinegraph_none`, which is not there; then for the user `kinegraph_none`, which is not there; then for one in a schema whose name opens with `pg_`, which Postgres keeps for its own.
///
/// Expected behavior:
/// - the first is `not_verified` with the host;
/// - the second is `not_admitted` with `3D000`, and the third with `28000`;
/// - the fourth is `not_made` with the schema.
#[test]
fn a_database_that_refuses_a_store_is_refused_by_what_it_answers() {
    let Some(place) = database("refusing") else {
        return;
    };
    run(async {
        let store = store(&place);
        let verified = Postgres {
            encryption: Encryption::Verified { ca: None },
            ..store.clone()
        };
        let no_database = Postgres {
            database: "kinegraph_none".to_owned(),
            ..store.clone()
        };
        let no_user = Postgres {
            user: "kinegraph_none".to_owned(),
            ..store.clone()
        };
        let reserved = Postgres {
            schema: "pg_kinegraph".to_owned(),
            ..store.clone()
        };

        let not_admitted = |sqlstate: &str| StoreRefused::DatabaseNotAdmitted {
            sqlstate: sqlstate.to_owned(),
        };
        for (store, refused) in [
            (
                verified,
                StoreRefused::NotVerified {
                    host: place.host.clone(),
                },
            ),
            (no_database, not_admitted("3D000")),
            (no_user, not_admitted("28000")),
            (
                reserved,
                StoreRefused::SchemaNotMade {
                    schema: "pg_kinegraph".to_owned(),
                },
            ),
        ] {
            assert_eq!(
                migrate_database(&store, moves).await,
                Err(StoreRefusal::Refused(refused))
            );
        }
    });
}

/// A database that is not reached is `store_unreachable`, with what the system said or the program's sentence where nothing was said; so is a file of the store's settings that is gone or holds no certificate as the store is reached (command line §5). No schema of a name that Postgres does not keep is asked for.
///
/// Scenario: a store is asked for at a port of this machine at which nothing listens; then at one whose listener never answers, with a limit of 50 milliseconds; then with a file of the password that is not there; then, to be verified, with a file of certificates that holds none; then in a schema whose name is 64 bytes long.
///
/// Expected behavior:
/// - the first says what the system says of a connection to that port;
/// - the second says that the time of `store.timeout` passed;
/// - the third says what the system says of the file, and the fourth that the file holds no certificate;
/// - the last is `not_made` with the schema.
#[test]
fn a_database_that_is_not_reached_is_unreachable() {
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port();
    drop(taken);
    let refused = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap_err();
    let missing = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("missing-password");
    let gone = std::fs::read(&missing).unwrap_err();
    let empty = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let store = Postgres {
        user: "kinegraph".to_owned(),
        host: "127.0.0.1".to_owned(),
        port,
        database: "kinegraph".to_owned(),
        encryption: Encryption::Disabled,
        password_file: None,
        schema: "kinegraph".to_owned(),
        pool: std::num::NonZeroUsize::MIN,
        timeout: Duration::from_secs(30),
    };
    let unanswered = Postgres {
        port: silent.local_addr().unwrap().port(),
        timeout: Duration::from_millis(50),
        ..store.clone()
    };
    let no_password = Postgres {
        password_file: Some(missing),
        ..store.clone()
    };
    let no_certificate = Postgres {
        encryption: Encryption::Verified {
            ca: Some(empty.clone()),
        },
        ..store.clone()
    };
    let too_long = Postgres {
        schema: "s".repeat(64),
        ..store.clone()
    };

    run(async {
        for (store, refusal) in [
            (&store, unreachable(&refused.to_string(), None)),
            (
                &unanswered,
                unreachable(
                    "The database did not answer within the time that `store.timeout` gives.",
                    None,
                ),
            ),
            (&no_password, unreachable(&gone.to_string(), None)),
            (
                &no_certificate,
                unreachable(&format!("{} holds no certificate", empty.display()), None),
            ),
            (
                &too_long,
                StoreRefusal::Refused(StoreRefused::SchemaNotMade {
                    schema: "s".repeat(64),
                }),
            ),
        ] {
            assert_eq!(migrate_database(store, moves).await, Err(refusal));
        }
    });
}
