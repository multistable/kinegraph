// SPDX-License-Identifier: Apache-2.0
//! What stands where a store would be, a store's version, kept in the table `store_version` of its schema, and the moves that take it forward: each move whole, with the version's step, in one transaction that takes a lock of its own first.
//!
//! What no move can change, since every build reads it before it moves anything, and the movers of two builds wait on each other through it: the name of the version's table, `store_version`; that it is an ordinary table whose column `one` is a `boolean` and whose column `version` is a `bigint`, without which a table of that name is another's, and no store's; the version, read from its one row; how what stands is read; and the key of the movers' lock, `0x6b67_7374` beside `hashtext` of the schema's name. `hashtext` is the server's own function, and all that is asked of it is that it gives the movers of one store on one server the same key.

use tokio_postgres::Row;
use tokio_postgres::types::{ToSql, Type};

use crate::database::Schema;
use crate::fault::{Fault, NotCommitted, unmade, unmoved};
use crate::transaction::{Connection, Ending, Part, Refusal, Statement, Transaction, Why};

/// The table of a store's version, in its schema.
const VERSION: &str = "store_version";

/// The first key of the lock that a move takes, beside the hash of the schema's name: the bytes of `kgst`, so that a lock of another program's is unlikely to meet it, and where one does, the two wait on each other and nothing else.
const LOCK_CLASS: i32 = 0x6b67_7374;

/// What stands where a store would be: one of four cases, matched whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// The database has no schema of the store's name.
    NoSchema,
    /// The schema is there and holds no relation, as Postgres counts them: no table, index, sequence, view or composite type. A schema that holds only functions, enumerations or domains is empty by it, and [`forward`] makes its store there.
    Empty,
    /// A store, at its version.
    Store {
        /// The version: the count of moves applied to the store.
        version: u32,
    },
    /// The schema holds tables and no version, and is no store: it has no ordinary table `store_version` with both a column `one` that is a `boolean` and a column `version` that is a `bigint`, or that table has no row, more than one, or one whose version is null or no count of moves.
    NotAStore,
}

/// What [`forward`] did: the version that it found, and the version that it left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moved {
    /// The version that it found, before any move: where another moved the store at the same time, the version that it found as it first held the lock. A schema that it made, or found empty, it found at 0.
    pub found: u32,
    /// The version that it left: the count of moves given.
    pub left: u32,
}

/// Returns the version that [`forward`] leaves a store at, given `moves`: their count, and `u32::MAX` where they are more.
#[must_use]
pub fn version_of(moves: &[&str]) -> u32 {
    u32::try_from(moves.len()).unwrap_or(u32::MAX)
}

/// Returns what stands in `schema` of the database that `connection` reaches, in a transaction that reads and writes nothing, with the connection, clean. It costs three round trips on a store, two where none stands: the look at the schema with `BEGIN`, the version where the schema holds its table, and the `COMMIT`. The look and the version are of one state of the database, as [`Connection::read`] holds it.
///
/// # Errors
///
/// As the transaction fails ([`Fault::Unreachable`], [`Fault::Refused`] and the rest).
pub async fn found(connection: Connection, schema: &Schema) -> Result<(Connection, Found), Fault> {
    let mut transaction = connection.read();
    let standing = standing(&mut transaction, schema, &[]).await;
    let stands = standing.map_err(|refusal| refusal.fault())?;
    let (connection, _) = (transaction.commit(&[]).await).map_err(NotCommitted::into_fault)?;
    Ok((connection, stands))
}

/// Applies to the store in `schema` of the database that `connection` reaches each of `moves` past its version, in order, and returns the connection, clean, with the version that it found and the version that it left: the count of `moves`. Where the database has no schema of that name, it makes the schema; where the schema holds nothing, it makes the table of the version in it, at 0.
///
/// `moves` is every move, in their one order, each the text of its statements, which name each table with its schema ([`Schema::table`]): the version is how many of them the store holds. Each move is applied with the version's step to the next in one transaction that first takes a lock of its own, transaction-scoped and named by the schema, and reads what stands and the version inside it; Postgres makes and changes tables inside a transaction. So a move is made whole or not at all, two that move one store at once apply each move once, the second waiting for the first's lock and then reading the version that the first left, which rests on a write's isolation, `READ COMMITTED`, and one that is stopped leaves a version from which the next goes on. A store at the count of `moves` is left as it is. No call of it has a limit of time, of the pool's or of the database's, since a move takes as long as what the store holds asks, and waits for another's as long as that one takes. A move's text begins and ends no transaction, since `forward` does both: one that does is not made whole, which a reader holds.
///
/// The version is kept in the one row of the table `store_version` of the schema, `version` a `bigint` from 0 to 2^32 − 1, beside `one`, its key, which is always true, so the table holds one row at most; [`version_of`] counts the moves, and nothing but `forward` writes it.
///
/// # Errors
///
/// [`Fault::NotAStore`] where the schema holds tables and no version, and [`Fault::Newer`] where the version is past the count of `moves`: the store is left as it is. [`Fault::Unmade`] where the database refuses to make the schema or the table of the version. A move that the database refuses for what a statement of it says or for what the store holds, from its first statement to its commit, is [`Fault::Unmoved`], with the version at which it was begun, which the store keeps; one that fails for another cause, a statement that was cancelled or a text that cannot be sent among them, is that cause's fault, as outside a move ([`Fault::Unreachable`], [`Fault::Locked`], [`Fault::Refused`], [`Fault::Failed`] and the rest). Where the first move fails so in the transaction that made the schema, or the table of the version, they are rolled back with it: the move is answered at 0, and what stood before stands, no schema or an empty one, as [`found`] reads it.
pub async fn forward(
    connection: Connection,
    schema: &Schema,
    moves: &[&str],
) -> Result<(Connection, Moved), Fault> {
    let given = version_of(moves);
    let class = LOCK_CLASS;
    let name = schema.name();
    let lock: [(&(dyn ToSql + Sync), Type); 2] = [(&class, Type::INT4), (&name, Type::TEXT)];
    let locking = Statement {
        text: "SELECT pg_catalog.pg_advisory_xact_lock($1, pg_catalog.hashtext($2))",
        parameters: &lock,
    };
    let stepping = format!("UPDATE {} SET version = $1", schema.table(VERSION));
    let mut first = None;
    let mut connection = connection;
    loop {
        let mut transaction = connection.moving();
        let standing = standing(&mut transaction, schema, &[locking]).await;
        let stands = standing.map_err(|refusal| refusal.fault())?;
        let (now, making) = match stands {
            Found::NoSchema => (0, made(schema, Making::SchemaAndVersion)),
            Found::Empty => (0, made(schema, Making::Version)),
            Found::Store { version } => (version, Vec::new()),
            Found::NotAStore => {
                drop(transaction.rollback().await?);
                return Err(Fault::NotAStore);
            }
        };
        let found = *first.get_or_insert(now);
        if now > given {
            drop(transaction.rollback().await?);
            return Err(Fault::Newer {
                found: now,
                moves: given,
            });
        }
        let step = usize::try_from(now).ok().and_then(|now| moves.get(now));
        let next = i64::from(now) + 1;
        let stepped: [(&(dyn ToSql + Sync), Type); 1] = [(&next, Type::INT8)];
        let mut parts: Vec<Part<'_>> = making.iter().map(|text| Part::Said(text)).collect();
        if let Some(step) = step {
            parts.push(Part::Said(step));
            parts.push(Part::Asked(Statement {
                text: &stepping,
                parameters: &stepped,
            }));
        }
        if let Err(refusal) = transaction.call(&parts, Ending::Commit).await {
            let making = refusal.part.is_some_and(|part| part < making.len()) || step.is_none();
            return Err(refusal.judged(|error| {
                if making {
                    unmade(error)
                } else {
                    unmoved(error, now)
                }
            }));
        }
        connection = transaction.ended();
        if step.is_none() {
            return Ok((connection, Moved { found, left: now }));
        }
    }
}

/// What [`forward`] makes where no store stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Making {
    /// The schema, and the table of the version in it, at 0.
    SchemaAndVersion,
    /// The table of the version, at 0, in a schema that is there.
    Version,
}

/// Returns the statements that make what `making` says in `schema`.
fn made(schema: &Schema, making: Making) -> Vec<String> {
    let table = schema.table(VERSION);
    let schema = match making {
        Making::SchemaAndVersion => Some(format!("CREATE SCHEMA {}", schema.quoted())),
        Making::Version => None,
    };
    schema
        .into_iter()
        .chain([
            format!(
                "CREATE TABLE {table} (one boolean PRIMARY KEY DEFAULT true CHECK (one), version bigint NOT NULL CHECK (version BETWEEN 0 AND 4294967295))"
            ),
            format!("INSERT INTO {table} (version) VALUES (0)"),
        ])
        .collect()
}

/// Returns what stands in `schema`, read in `transaction` after `before`, which are sent first in the same call: in the first call, whether the schema is there, holds any relation, and holds the table of the version, which is an ordinary table of its name with both columns that `made` makes, each of its type; and where it holds that table, in a second call, the version, where the table has one row and that row holds a count. No more than two rows are read, since another program's table may hold any number.
async fn standing(
    transaction: &mut Transaction,
    schema: &Schema,
    before: &[Statement<'_>],
) -> Result<Found, Refusal> {
    let name = schema.name();
    let version = VERSION;
    let asked: [(&(dyn ToSql + Sync), Type); 2] = [(&name, Type::TEXT), (&version, Type::TEXT)];
    let looking = Statement {
        text: "SELECT n.oid IS NOT NULL, \
               EXISTS (SELECT FROM pg_catalog.pg_class AS c WHERE c.relnamespace = n.oid), \
               EXISTS (SELECT FROM pg_catalog.pg_class AS c \
                       JOIN pg_catalog.pg_attribute AS o ON o.attrelid = c.oid \
                       AND o.attname = 'one' \
                       AND o.atttypid = 'pg_catalog.bool'::pg_catalog.regtype \
                       JOIN pg_catalog.pg_attribute AS v ON v.attrelid = c.oid \
                       AND v.attname = 'version' \
                       AND v.atttypid = 'pg_catalog.int8'::pg_catalog.regtype \
                       WHERE c.relnamespace = n.oid AND c.relname = $2 AND c.relkind = 'r') \
               FROM (SELECT $1::text AS name) AS asked \
               LEFT JOIN pg_catalog.pg_namespace AS n ON n.nspname = asked.name",
        parameters: &asked,
    };
    let parts: Vec<Part<'_>> = before
        .iter()
        .copied()
        .chain([looking])
        .map(Part::Asked)
        .collect();
    let answers = transaction.call(&parts, Ending::Open).await?;
    let (there, holds, kept) = answers
        .last()
        .and_then(|rows| rows.first())
        .map(flags)
        .transpose()
        .map_err(unread)?
        .unwrap_or((false, false, false));
    if !there {
        return Ok(Found::NoSchema);
    }
    if !kept {
        return Ok(if holds {
            Found::NotAStore
        } else {
            Found::Empty
        });
    }
    let reading = format!("SELECT version FROM {} LIMIT 2", schema.table(VERSION));
    let answers = transaction
        .call(
            &[Part::Asked(Statement {
                text: &reading,
                parameters: &[],
            })],
            Ending::Open,
        )
        .await?;
    let [row] = answers.first().map(Vec::as_slice).unwrap_or_default() else {
        return Ok(Found::NotAStore);
    };
    let version: Option<i64> = row.try_get(0).map_err(unread)?;
    Ok(version
        .and_then(|version| u32::try_from(version).ok())
        .map_or(Found::NotAStore, |version| Found::Store { version }))
}

/// Returns the three answers of the look at a schema: whether it is there, holds any relation, and holds the table of the version.
fn flags(row: &Row) -> Result<(bool, bool, bool), tokio_postgres::Error> {
    Ok((row.try_get(0)?, row.try_get(1)?, row.try_get(2)?))
}

/// Returns a refusal for a value that the driver could not read from a row.
const fn unread(error: tokio_postgres::Error) -> Refusal {
    Refusal {
        part: None,
        why: Why::Failed(error),
        unsettled: false,
    }
}
