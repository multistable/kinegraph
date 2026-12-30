// SPDX-License-Identifier: Apache-2.0
//! A server takes its `postgres` store as it starts, by the table of versions §3, over a real database: served as it stands at the build's version or the next, made and moved in development where it is older or not there, refused in production, and refused in either mode where it is newer than the next; held before it is read (command line §5, "Why a store is refused"), and left as it was where it is refused.

use std::cell::Cell;

use kinegraph_store::{StoreRefusal, served_database};
use output::StoreRefused;
use postgres::{Connection, Database, Fault, Found, Pool, Schema};
use settings::Mode;

use crate::database::{moves, store};
use crate::place::{Place, database, moving, run, said_to, stands};

/// The two modes of a server.
const MODES: [Mode; 2] = [Mode::Development, Mode::Production];

/// Returns `connection` as a check of holding that refuses nothing gives it back.
async fn nobody_s(
    connection: Connection,
    _: &Schema,
) -> Result<(Connection, Option<StoreRefused>), Fault> {
    Ok((connection, None))
}

/// Takes the store in the schema of `place` for a server in `mode`, of a build of [`moves`], held by a check that refuses nothing, and returns what stands there as the pool that it is handed reads it, or the refusal.
async fn taken(place: &Database, mode: Mode) -> Result<Found, StoreRefusal> {
    let store = store(place);
    let taken = served_database(&store, moves, mode, nobody_s).await?;
    Ok(stands(&taken.pool, &place.schema).await.unwrap())
}

/// Moves the store in the schema of `place` to `version` by [`moves`], and by moves past them that each make one table more.
async fn moved_to(place: &Database, version: usize) {
    let schema = &place.schema;
    let past = (moves(schema).len()..version).map(|at| {
        format!(
            "CREATE TABLE {} (id bigint)",
            schema.table(&format!("past_{at}"))
        )
    });
    let all: Vec<String> = moves(schema)
        .into_iter()
        .chain(past)
        .take(version)
        .collect();
    let texts: Vec<&str> = all.iter().map(String::as_str).collect();
    let pool = Pool::new(place).unwrap();
    moving(&pool, schema, &texts).await.unwrap();
}

/// Returns what stands in the schema of `place`.
async fn left(place: &Database) -> Found {
    let pool = Pool::new(place).unwrap();
    stands(&pool, &place.schema).await.unwrap()
}

/// Returns `version`, of a build at 2, with the version of the store, where there is one.
fn version(store_version: Option<u32>) -> StoreRefusal {
    StoreRefusal::Refused(StoreRefused::Version {
        server_version: 2,
        store_version,
    })
}

/// Returns three places of a test's own: one whose schema is not there, one whose schema holds nothing, and one that holds a store at version 1; or none where there is no database.
fn older_or_not_there(word: &str) -> Option<[Place; 3]> {
    let [gone, empty, older] =
        ["gone", "empty", "older"].map(|state| database(&format!("{word}{state}")));
    let places = [gone?, empty?, older?];
    run(async {
        let [gone, _, older] = &places;
        let dropping = format!("DROP SCHEMA {}", gone.schema.quoted());
        said_to(&Pool::new(gone).unwrap(), &[&dropping]).await;
        moved_to(older, 1).await;
    });
    Some(places)
}

/// A store at the build's version, and one at the next, is served as it stands in either mode (versions §3).
///
/// Scenario: a build of two moves takes, in development and in production, a store at version 2, and then the store once another build has moved it to 3.
///
/// Expected behavior:
/// - each is served, and the pool that the server is handed finds the store at the version that it was at, 2, and then 3.
#[test]
fn a_postgres_store_at_the_build_s_version_or_the_next_is_served_as_it_stands() {
    let Some(place) = database("served") else {
        return;
    };
    run(async {
        for version in [2, 3] {
            moved_to(&place, version).await;
            for mode in MODES {
                let version = u32::try_from(version).unwrap();
                assert_eq!(taken(&place, mode).await, Ok(Found::Store { version }));
            }
        }
    });
}

/// A server in development makes and moves a store that is older, or not there, as `migrate` does (versions §3).
///
/// Scenario: a build of two moves takes, in development, a store whose schema is not there, one whose schema holds nothing, and one at version 1.
///
/// Expected behavior:
/// - each is served, and the pool that the server is handed finds the store at 2.
#[test]
fn a_server_in_development_makes_and_moves_a_postgres_store_that_is_older_or_not_there() {
    let Some(places) = older_or_not_there("made") else {
        return;
    };
    run(async {
        for place in &places {
            assert_eq!(
                taken(place, Mode::Development).await,
                Ok(Found::Store { version: 2 })
            );
        }
    });
}

/// A server in production refuses a store that is older, or not there, and makes and moves nothing (versions §3).
///
/// Scenario: a build of two moves takes, in production, a store whose schema is not there, one whose schema holds nothing, and one at version 1.
///
/// Expected behavior:
/// - each is `store_refused` with `version`, of a build at 2: the first two with no store's version, and the third with a store at 1;
/// - the database has no schema of the first's name, the second's holds nothing, and the third's store is at 1.
#[test]
fn a_server_in_production_refuses_a_postgres_store_that_is_older_or_not_there() {
    let Some(places) = older_or_not_there("refused") else {
        return;
    };
    run(async {
        let as_they_were = [
            (None, Found::NoSchema),
            (None, Found::Empty),
            (Some(1), Found::Store { version: 1 }),
        ];
        for (place, (at, stood)) in places.iter().zip(as_they_were) {
            assert_eq!(taken(place, Mode::Production).await, Err(version(at)));
            assert_eq!(left(place).await, stood);
        }
    });
}

/// A store newer than the next, and a schema that holds a table and no store's version, are refused in either mode, and left as they are (versions §3, command line §5).
///
/// Scenario: a build of two moves takes, in development and in production, a store at version 4, and one in a schema that holds the table `other` alone.
///
/// Expected behavior:
/// - the first is `store_refused` with `version`, of a build at 2 and a store at 4, and stays at 4;
/// - the second is `store_refused` with `not_a_store`, with the schema, and is no store after it.
#[test]
fn a_postgres_store_newer_than_the_next_or_none_is_refused_in_either_mode() {
    let (Some(newer), Some(other)) = (database("newer"), database("other")) else {
        return;
    };
    let schema = other.schema.name().to_owned();
    let not_a_store = StoreRefusal::Refused(StoreRefused::SchemaNotAStore { schema });
    run(async {
        moved_to(&newer, 4).await;
        let making = format!("CREATE TABLE {} (id bigint)", other.schema.table("other"));
        said_to(&Pool::new(&other).unwrap(), &[&making]).await;

        for mode in MODES {
            assert_eq!(taken(&newer, mode).await, Err(version(Some(4))));
            assert_eq!(taken(&other, mode).await, Err(not_a_store.clone()));
        }

        assert_eq!(left(&newer).await, Found::Store { version: 4 });
        assert_eq!(left(&other).await, Found::NotAStore);
    });
}

/// A store is held before it is read, and only where this build can read whose it is: one that the check of holding refuses is refused so before its version is judged or it is moved, and the check is handed none that is newer than the next or not there (command line §5, "Why a store is refused").
///
/// Scenario: a build of two moves takes stores by a check that counts how often it is handed one, with the schema, and refuses each as the other runner's: one at version 1, in development and in production; one at the next, 3; one at 4; and one that is not there, in development.
///
/// Expected behavior:
/// - the store at 1 is `other_runner` in each mode, and stays at 1; so is the store at the next;
/// - the check was handed each of the three once, with its own schema;
/// - the store at 4 is `version`, and the one that was not there is made at 2, the check handed neither.
#[test]
fn a_postgres_store_refused_as_it_is_held_is_neither_read_nor_moved() {
    let (Some(older), Some(next), Some(newer), Some(gone)) = (
        database("heldolder"),
        database("heldnext"),
        database("heldnewer"),
        database("heldgone"),
    ) else {
        return;
    };
    let handed = Cell::new(0);
    let other = StoreRefusal::Refused(StoreRefused::OtherRunner);
    let taken = async |place: &Database, mode| {
        let holding = async |connection, schema: &Schema| {
            assert_eq!(schema, &place.schema);
            handed.set(handed.get() + 1);
            Ok((connection, Some(StoreRefused::OtherRunner)))
        };
        let store = store(place);
        let taken = served_database(&store, moves, mode, holding).await;
        taken.map(|_| ())
    };
    run(async {
        moved_to(&older, 1).await;
        moved_to(&next, 3).await;
        moved_to(&newer, 4).await;

        for mode in MODES {
            assert_eq!(taken(&older, mode).await, Err(other.clone()));
        }
        assert_eq!(taken(&next, Mode::Development).await, Err(other));
        assert_eq!(handed.replace(0), 3);
        assert_eq!(
            taken(&newer, Mode::Development).await,
            Err(version(Some(4)))
        );
        assert_eq!(taken(&gone, Mode::Development).await, Ok(()));

        assert_eq!(handed.get(), 0);
        assert_eq!(left(&older).await, Found::Store { version: 1 });
        assert_eq!(left(&gone).await, Found::Store { version: 2 });
    });
}

/// What Postgres meets as a store is held, and what a host meets on a store that it took, is the refusal that it is at any stage, and a store that another build moves past this one's version as it is held is refused as its moves find it.
///
/// Scenario: a build of two moves takes, in development, a store at version 1: held by a check that meets a lock that is not to be had; then by one in which another build moves the store to 3; then, once the store is at 3, by one that refuses nothing, and the host asks for the refusal of a schema that is no store, and of a store at 4.
///
/// Expected behavior:
/// - the first is `store_refused` with `in_use`, with the database's code;
/// - the second is `version`, of a build at 2 and a store at 3;
/// - what the host asks is `not_a_store`, with the store's schema, and `version`, of a build at 2 and a store at 4.
#[test]
fn what_postgres_meets_as_a_store_is_held_or_once_it_is_taken_is_its_refusal() {
    let Some(place) = database("heldmet") else {
        return;
    };
    let store = store(&place);
    let mode = Mode::Development;
    run(async {
        moved_to(&place, 1).await;
        let sqlstate = "55P03".to_owned();

        let locked = served_database(&store, moves, mode, async |_, _: &Schema| {
            Err(Fault::Locked {
                sqlstate: sqlstate.clone(),
            })
        })
        .await
        .map(|_| ());
        let moved = served_database(&store, moves, mode, async |connection, _: &Schema| {
            moved_to(&place, 3).await;
            Ok((connection, None))
        })
        .await
        .map(|_| ());
        let taken = served_database(&store, moves, mode, nobody_s).await;

        let in_use = StoreRefused::DatabaseInUse { sqlstate };
        assert_eq!(locked, Err(StoreRefusal::Refused(in_use)));
        assert_eq!(moved, Err(version(Some(3))));
        let taken = taken.map_err(|_| ()).unwrap();
        let schema = place.schema.name().to_owned();
        let not_a_store = StoreRefusal::Refused(StoreRefused::SchemaNotAStore { schema });
        assert_eq!(taken.refusal(Fault::NotAStore), not_a_store);
        let newer = Fault::Newer { found: 4, moves: 2 };
        assert_eq!(taken.refusal(newer), version(Some(4)));
    });
}
