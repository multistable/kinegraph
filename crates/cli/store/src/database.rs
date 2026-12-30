// SPDX-License-Identifier: Apache-2.0
//! A `postgres` store, as its settings name it (settings §2): reached, its version read, made where it is missing and moved forward by the moves that a host hands it (versions §3), or refused with the reason that the command line gives (command line §5).
//!
//! The store is the tables in one schema of the database. Where the database has no schema of the name, or the schema holds nothing, there is no store, and one is made: the schema where it is not there, and the tables in it. A schema that holds a table and no store's version is no store, and is refused and left as it is. The moves are one list, in their one order, as a `sqlite` store's are, and each is made as [`postgres::forward`] makes it, whole or not at all: two that move one store at once make each move once, the second waiting for the first, with no limit.

use output::{Migrated, MoveNotMade, StoreRefused, StoreUnreachable};
use postgres::{
    Database, Encryption, Fault, Found, Moved, Pool, Roots, Schema, forward, found, version_of,
};

use crate::StoreRefusal;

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
    let Some(schema) = Schema::named(&store.schema) else {
        return Err(StoreRefusal::Refused(StoreRefused::SchemaNotMade {
            schema: cli_runtime::cut(&store.schema),
        }));
    };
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

/// Returns the refusal of the `postgres` store `store`, of a build at `server_version`, for what Postgres met there (command line §5). The host and the schema are cut as texts that the caller gave (command line §10), and nothing that the database said beside its code is held where its row gives it no key.
///
/// - A database that is reached, and whose connection is not verified, is `not_verified`, with its host: it offers no encryption, its certificate or its name is not verified, or the handshake fails.
/// - A schema that holds tables and no store's version, or for that version what no move writes, is `not_a_store`, with the schema.
/// - A database that refuses the connection, or the use of the schema and its tables, is `not_admitted`, with its code: a user or a password that it refuses, a database that it does not have, a privilege that the user lacks.
/// - A lock that is not to be had, or a deadlock that the database ended, is `in_use`, with its code.
/// - A schema, or the table of the version in it, that the database refuses to make is `not_made`, with the schema.
/// - A version past the count of the moves is `version`, with the version found.
/// - A move that the database refused for what a statement of it says or for what the store holds is `not_moved`, with the version at which it was begun, and what the database said.
/// - Any other failure is `store_unreachable`, with the database's code where it gave one: a database that does not answer, or not in time, or that cannot serve for now; a file of the password or of certificates that cannot be read, or that holds no certificate; and a statement that failed for another cause.
#[must_use]
pub fn database_refusal(
    fault: Fault,
    store: &settings::Postgres,
    server_version: u32,
) -> StoreRefusal {
    let schema = || cli_runtime::cut(&store.schema);
    let unreachable = |why, sqlstate| StoreRefusal::Unreachable(StoreUnreachable { why, sqlstate });
    let refused = match fault {
        Fault::Unreachable { said }
        | Fault::PasswordUnread { said }
        | Fault::RootsUnread { said } => return unreachable(said, None),
        Fault::Waited => return unreachable(WAITED.to_owned(), None),
        Fault::CannotServe { sqlstate } => {
            return unreachable(CANNOT_SERVE.to_owned(), Some(sqlstate));
        }
        Fault::Failed { sqlstate, said } => return unreachable(said, sqlstate),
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
