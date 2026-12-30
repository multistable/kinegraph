// SPDX-License-Identifier: Apache-2.0
//! A `postgres` store, as its settings name it (settings §2): reached, its version read, made where it is missing and moved forward by the moves that a host hands it (versions §3), or refused with the reason that the command line gives (command line §5).
//!
//! The store is the tables in one schema of the database. Where the database has no schema of the name, or the schema holds nothing, there is no store, and one is made: the schema where it is not there, and the tables in it. A schema that holds a table and no store's version is no store, and is refused and left as it is. [`migrate_database`] makes and moves a store so, and [`served_database`] takes the one that a server serves, by the table of versions §3 that `served` keeps for a `sqlite` store. The moves are one list, in their one order, as a `sqlite` store's are, and each is made as [`postgres::forward`] makes it, whole or not at all: two that move one store at once make each move once, the second waiting for the first, with no limit.

use std::sync::Arc;

use output::{Migrated, MoveNotMade, StoreRefused, StoreUnreachable};
use postgres::{
    Connection, Database, Encryption, Fault, Found, Moved, Pool, Roots, Schema, forward, found,
    version_of,
};
use settings::Mode;

use crate::{Judged, StoreRefusal, judged};

/// What `store_unreachable` gives as `why` where the database gave no answer in time: the wrapper of the database says that the time passed, and no words.
const WAITED: &str = "The database did not answer within the time that `store.timeout` gives.";

/// What `store_unreachable` gives as `why` where the database answers that it cannot serve for now, beside the code that it answers with: the wrapper gives the code alone.
const CANNOT_SERVE: &str = "The database answers that it cannot serve for now.";

/// Reaches the `postgres` store that `store` names, makes it where it is missing, moves it forward by the moves that `moves` gives for its schema to the count of them, and returns the version found and the version left (versions §3).
///
/// The version found is none where the schema was not there, or held nothing, as the store was reached, and no other had made and moved it before this did; where another had, it is the version that the other left. A store at the count of the moves is left as it is.
///
/// A connection, and the reading of the version, are waited for as long as `store.timeout` says; the moves, and another's moves of the same store, as long as they take.
///
/// It is awaited on a runtime with its sockets and its clock, which the caller makes and which holds the connections.
///
/// # Errors
///
/// The refusal that [`database_refusal`] gives of what Postgres met, among them `version` where the store is newer than the count of the moves, and `not_moved` where a move was not made.
pub async fn migrate_database(
    store: &settings::Postgres,
    moves: impl FnOnce(&Schema) -> Vec<String>,
) -> Result<Migrated, StoreRefusal> {
    let schema = schema(store)?;
    let moves = moves(&schema);
    let moves: Vec<&str> = moves.iter().map(String::as_str).collect();
    let migrated = moved(&database(store, schema), &moves).await;
    migrated.map_err(|fault| database_refusal(fault, store, version_of(&moves)))
}

/// Makes each of `moves` past the version of the store in `database`, and returns the version found and the version left, as [`migrate_database`] says.
async fn moved(database: &Database, moves: &[&str]) -> Result<Migrated, Fault> {
    let pool = Pool::new(database)?;
    let (connection, stood) = found(pool.take().await?, &database.schema).await?;
    let (_, Moved { found, left }) = forward(connection, &database.schema, moves).await?;
    let found = match stood {
        Found::NoSchema | Found::Empty if found == 0 => None,
        Found::NoSchema | Found::Empty | Found::Store { version: _ } | Found::NotAStore => {
            Some(found)
        }
    };
    Ok(Migrated { left, found })
}

/// A `postgres` store that a server took as it started, by [`served_database`].
pub struct TakenDatabase<'s> {
    /// The pool of the connections to its database, which each context's adapter shares.
    pub pool: Arc<Pool>,
    /// The settings that name it.
    store: &'s settings::Postgres,
    /// The version of the build: the count of its moves.
    server_version: u32,
}

impl TakenDatabase<'_> {
    /// Returns the refusal of the store, of the build whose moves took it, for `fault`, which a host met on it through the pool: the refusal that [`database_refusal`] gives.
    #[must_use]
    pub fn refusal(&self, fault: Fault) -> StoreRefusal {
        database_refusal(fault, self.store, self.server_version)
    }
}

/// Reaches the `postgres` store that `store` names, as a server in `mode` takes it as it starts, and returns the pool of its database's connections (versions §3, its table).
///
/// - A store at the version of the build of the moves that `moves` gives for its schema, their count, or at the next, is served as it stands, in either mode, and nothing is moved.
/// - A store that is older, or not there, is made and moved by a server in development as [`migrate_database`] makes and moves it, and refused by one in production, which makes and moves nothing.
/// - A store newer than the next is refused, in either mode.
///
/// The store is first held, then read (command line §5, "Why a store is refused"). *Holding* it, `holding` is handed the connection and the schema of the store, and gives the connection back with why the store is refused there, as `other_runner` where the other runner has served it, or a fault of what Postgres met. It is handed none of a store newer than the next, since this build cannot read whether the other runner served such a store, so it finds nothing at holding, and reading refuses it as `version`; and none of a store that is not there, which no runner has served. *Reading* it, its version is judged by the table above, as it stood before it was held: one that another moves past the build's version between that and the first move is refused as its moves find it.
///
/// Each call to the database is bounded by the pool's own limit, `store.timeout`, and the moves by none, as [`migrate_database`] says; and it is awaited on such a runtime. The connections that it made end with that runtime, and the pool makes others on the next that takes from it.
///
/// # Errors
///
/// The refusal that `holding` gives; `version` where the store is at a version that the server does not serve, or where a server in production finds none, with the store's version where there is a store; and otherwise the refusal that [`database_refusal`] gives of what Postgres met, as holding it or as [`migrate_database`] answers it.
pub async fn served_database<'s>(
    store: &'s settings::Postgres,
    moves: impl FnOnce(&Schema) -> Vec<String>,
    mode: Mode,
    holding: impl AsyncFnOnce(Connection, &Schema) -> Result<(Connection, Option<StoreRefused>), Fault>,
) -> Result<TakenDatabase<'s>, StoreRefusal> {
    let schema = schema(store)?;
    let moves = moves(&schema);
    let moves: Vec<&str> = moves.iter().map(String::as_str).collect();
    let server_version = version_of(&moves);
    let refused = |fault| database_refusal(fault, store, server_version);
    let pool = Pool::new(&database(store, schema)).map_err(refused)?;
    let schema = pool.schema();
    let connection = pool.take().await.map_err(refused)?;
    let (mut connection, stood) = found(connection, schema).await.map_err(refused)?;
    let at = match stood {
        Found::NoSchema | Found::Empty => None,
        Found::Store { version } => Some(version),
        Found::NotAStore => return Err(refused(Fault::NotAStore)),
    };
    if at.is_some_and(|at| at <= server_version.saturating_add(1)) {
        let (held, why) = holding(connection, schema).await.map_err(refused)?;
        if let Some(why) = why {
            return Err(StoreRefusal::Refused(why));
        }
        connection = held;
    }
    match judged(mode, at, server_version) {
        Judged::Served => {}
        Judged::Moved => {
            (forward(connection, schema, &moves).await).map_err(refused)?;
        }
        Judged::Unserved => {
            return Err(StoreRefusal::Refused(StoreRefused::Version {
                server_version,
                store_version: at,
            }));
        }
    }
    Ok(TakenDatabase {
        pool: Arc::new(pool),
        store,
        server_version,
    })
}

/// Returns the schema that `store` names.
///
/// # Errors
///
/// `not_made`, with the schema, where Postgres makes none of that name, which settings that were read never hold.
fn schema(store: &settings::Postgres) -> Result<Schema, StoreRefusal> {
    Schema::named(&store.schema).ok_or_else(|| {
        StoreRefusal::Refused(StoreRefused::SchemaNotMade {
            schema: cli_runtime::cut(&store.schema),
        })
    })
}

/// Returns where the database of `store` is, with the store in `schema`, as the wrapper takes it.
fn database(store: &settings::Postgres, schema: Schema) -> Database {
    Database {
        user: store.user.clone(),
        host: store.host.clone(),
        port: store.port,
        name: store.database.clone(),
        encryption: match &store.encryption {
            settings::Encryption::Verified { ca: Some(ca) } => {
                Encryption::Verified(Roots::File(ca.clone()))
            }
            settings::Encryption::Verified { ca: None } => Encryption::Verified(Roots::Machine),
            settings::Encryption::Disabled => Encryption::Disabled,
        },
        password_file: store.password_file.clone(),
        schema,
        connections: store.pool,
        limit: store.timeout,
    }
}

/// Returns the refusal of the `postgres` store `store`, of a build at `server_version`, for what Postgres met there (command line §5). The host, the schema and the path of the file of certificates are cut as texts that the caller gave (command line §10), and nothing that the database said beside its code is held where its row gives it no key.
///
/// - A database that is reached, and whose connection is not verified, is `not_verified`, with its host: it offers no encryption, its certificate or its name is not verified, or the TLS of the connection is refused for another cause.
/// - A schema that holds tables, such as another program's table of the version's name, and no store's version, or for that version what no move writes, is `not_a_store`, with the schema.
/// - A database that refuses the connection, or the use of the schema and its tables, is `not_admitted`, with its code: a user or a password that it refuses, a database that it does not have or that takes no connections, a privilege that the user lacks.
/// - A lock that is not to be had, or a deadlock that the database ended, is `in_use`, with its code.
/// - A schema, or the table of the version in it, that the database refuses to make is `not_made`, with the schema.
/// - A version past the count of the moves is `version`, with the version found.
/// - A move that the database refused for what a statement of it says or for what the store holds is `not_moved`, with the version at which it was begun, and what the database said.
/// - Any other failure is `store_unreachable`, with the database's code where it gave one: a database that does not answer, or not in time, that ends the session, or that cannot serve for now; a file of the password or of certificates that cannot be read, or one of certificates that is not in PEM or holds no certificate; and a statement that failed for another cause.
#[must_use]
pub fn database_refusal(
    fault: Fault,
    store: &settings::Postgres,
    server_version: u32,
) -> StoreRefusal {
    let schema = || cli_runtime::cut(&store.schema);
    let unreachable = |why, sqlstate| StoreRefusal::Unreachable(StoreUnreachable { why, sqlstate });
    let refused = match fault {
        Fault::Unreachable { sqlstate, said } | Fault::Failed { sqlstate, said } => {
            return unreachable(said, sqlstate);
        }
        Fault::PasswordUnread { said } => return unreachable(said, None),
        Fault::RootsUnread { said } => {
            return unreachable(with_its_path_cut(said, &store.encryption), None);
        }
        Fault::Waited => return unreachable(WAITED.to_owned(), None),
        Fault::CannotServe { sqlstate } => {
            return unreachable(CANNOT_SERVE.to_owned(), Some(sqlstate));
        }
        Fault::Unverified(_) => StoreRefused::NotVerified {
            host: cli_runtime::cut(&store.host),
        },
        Fault::Refused { sqlstate, said: _ } => StoreRefused::DatabaseNotAdmitted { sqlstate },
        Fault::Locked { sqlstate } => StoreRefused::DatabaseInUse { sqlstate },
        Fault::Unmade {
            sqlstate: _,
            said: _,
        } => StoreRefused::SchemaNotMade { schema: schema() },
        Fault::NotAStore => StoreRefused::SchemaNotAStore { schema: schema() },
        Fault::Newer { found, moves: _ } => StoreRefused::Version {
            server_version,
            store_version: Some(found),
        },
        Fault::Unmoved {
            at,
            sqlstate: _,
            said,
        } => StoreRefused::NotMoved {
            server_version,
            store_version: at,
            cause: MoveNotMade::Refused { said },
        },
    };
    StoreRefusal::Refused(refused)
}

/// Returns `said`, what was met at the file of certificates that `encryption` names, with that file's path cut where `said` holds it.
fn with_its_path_cut(said: String, encryption: &settings::Encryption) -> String {
    match encryption {
        settings::Encryption::Verified { ca: Some(ca) } => {
            said.replace(&*ca.to_string_lossy(), &cli_runtime::cut_path(ca))
        }
        settings::Encryption::Verified { ca: None } | settings::Encryption::Disabled => said,
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;
    use std::path::PathBuf;
    use std::time::Duration;

    use postgres::{Database, Encryption, Roots, Schema};

    use super::database;

    /// Each setting of a `postgres` store is the part of the database's place that it names (settings §2), and no part has a value of the crate's own.
    ///
    /// Scenario: a store with a value of its own for every setting, verified by a file of certificates, is given as the wrapper takes it; then verified by none; then not encrypted.
    ///
    /// Expected behavior:
    /// - the first has the user, the host, the port, the name, the file of certificates, the file of the password, the schema, the connections and the limit of the settings;
    /// - the second differs in this alone, that the machine's certificates verify the database; and the third, that it is not encrypted.
    #[test]
    fn each_setting_of_a_postgres_store_is_a_part_of_its_place() {
        let store = settings::Postgres {
            user: "flows".to_owned(),
            host: "db.example".to_owned(),
            port: 5433,
            database: "kept".to_owned(),
            encryption: settings::Encryption::Verified {
                ca: Some(PathBuf::from("/ca.pem")),
            },
            password_file: Some(PathBuf::from("/password")),
            schema: "runs".to_owned(),
            pool: NonZeroUsize::MIN,
            timeout: Duration::from_secs(7),
        };
        let place = Database {
            user: "flows".to_owned(),
            host: "db.example".to_owned(),
            port: 5433,
            name: "kept".to_owned(),
            encryption: Encryption::Verified(Roots::File(PathBuf::from("/ca.pem"))),
            password_file: Some(PathBuf::from("/password")),
            schema: Schema::named("runs").unwrap(),
            connections: NonZeroUsize::MIN,
            limit: Duration::from_secs(7),
        };
        let with = |encryption| {
            let store = settings::Postgres {
                encryption,
                ..store.clone()
            };
            database(&store, Schema::named(&store.schema).unwrap())
        };

        assert_eq!(with(store.encryption.clone()), place);
        assert_eq!(
            with(settings::Encryption::Verified { ca: None }),
            Database {
                encryption: Encryption::Verified(Roots::Machine),
                ..place.clone()
            }
        );
        assert_eq!(
            with(settings::Encryption::Disabled),
            Database {
                encryption: Encryption::Disabled,
                ..place
            }
        );
    }
}
