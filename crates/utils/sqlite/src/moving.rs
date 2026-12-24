// SPDX-License-Identifier: Apache-2.0
//! A database's version, SQLite's `user_version`, and the moves that take it forward: each move whole, with the version's step, in one transaction that takes the write lock at its start.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use rusqlite::{Connection, OptionalExtension};

use crate::fault::{Fault, fault, unmoved};
use crate::opening::{Keys, foreign_keys};
use crate::write;

/// What [`forward`] did: the version that it found, and the version that it left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moved {
    /// The version that it found, before any move: where another moved the database at the same time, the version that it found as it first held the write lock.
    pub found: u32,
    /// The version that it left: the count of moves given.
    pub left: u32,
}

/// Returns the version of the database that `connection` reaches: its `user_version`, the count of moves applied to it.
///
/// # Errors
///
/// [`Fault::BelowZero`] where it is below 0, which no move writes; otherwise as SQLite fails ([`Fault::NotADatabase`], [`Fault::Busy`] and the rest).
pub fn version(connection: &Connection) -> Result<u32, Fault> {
    let found: i64 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|error| fault(&error))?;
    u32::try_from(found).map_err(|_| Fault::BelowZero { found })
}

/// Returns the version that [`forward`] leaves a database at, given `moves`: their count, and `u32::MAX` where they are more.
#[must_use]
pub fn version_of(moves: &[&str]) -> u32 {
    u32::try_from(moves.len()).unwrap_or(u32::MAX)
}

/// Applies to the database that `connection` reaches each of `moves` past its version, in order, and returns the version that it found and the version that it left: the count of `moves`.
///
/// `moves` is every move, in their one order, each the text of its statements: the version is how many of them the database holds. Each move is applied with the version's step to the next in one transaction, which takes the write lock at its start and reads the version inside it. So a move is made whole or not at all, two that move one database at once apply each move once, and one that is stopped leaves a version from which the next goes on. A database at the count of `moves` is left as it is.
///
/// Each move runs with `foreign_keys = OFF`, as SQLite's page on changing a table asks (its steps 1, 10 and 12), so that a move may rebuild a table that another references, and no row is deleted, nor a move refused, for a reference along the way. Before a move commits, `PRAGMA foreign_key_check` is run in its transaction, and where a row then references no row, the move is rolled back. The row may have been there before the move, written by a connection whose keys were off: then the database is moved no further until the row is mended, which is what a store whose references are broken should meet. `foreign_keys = ON` is given back, and read back, on every way out of `forward`, a fault's too, where the caller holds no transaction open; inside one, SQLite changes no connection's keys, and `forward` fails as it begins its own.
///
/// A move's text begins and ends no transaction and writes no version, since `forward` does both. While a move's text runs, SQLite's authorizer refuses a statement that begins or ends a transaction, so such a move is [`Fault::Unmoved`] and nothing of it is made; a savepoint is allowed, since it stays inside the move's transaction. A connection has one authorizer: `forward` takes it for the moves, and leaves none.
///
/// # Errors
///
/// [`Fault::Newer`] where the version is past the count of `moves`, and [`Fault::BelowZero`] where it is below 0: the database is left as it is. A move that SQLite refuses for what a statement of it says or for what the database holds, from the first statement of its text to its commit, one that begins or ends a transaction among them, is [`Fault::Unmoved`]; one that SQLite fails for another cause is the fault of that cause, as outside a move ([`Fault::Busy`], [`Fault::NotADatabase`], [`Fault::Refused`] or [`Fault::Failed`]); one after which a row references no row is [`Fault::Dangling`]. Each of the two says the version at which the move was begun, and the database is left at it. [`Fault::Unsettled`] where `foreign_keys` reads back as another value than the one given: then a move would not run as this says, or the connection would go on without its keys. Where `forward` fails twice, a move's fault and then the giving back of `foreign_keys = ON`, it answers the first. Otherwise as SQLite fails ([`Fault::Busy`] where another connection held the write lock for longer than the busy time, and the rest).
pub fn forward(connection: &mut Connection, moves: &[&str]) -> Result<Moved, Fault> {
    let moving = Arc::new(AtomicBool::new(false));
    let outcome = foreign_keys(connection, &Keys::Off)
        .and_then(|()| guarded(connection, &moving))
        .and_then(|()| applied(connection, moves, &moving));
    let unguarded = connection
        .authorizer(None::<fn(AuthContext<'_>) -> Authorization>)
        .map_err(|error| fault(&error));
    let restored = foreign_keys(connection, &Keys::On);
    let outcome = outcome?;
    unguarded.and(restored).map(|()| outcome)
}

/// Gives `connection` an authorizer that refuses a statement that begins or ends a transaction while `moving` is set, as it is while a move's text runs, and allows every other.
///
/// A connection has one authorizer, which rusqlite sets on the connection itself, and a transaction lends its connection only to be read: so the authorizer stands for the whole of [`forward`], and `moving` says when it refuses.
fn guarded(connection: &mut Connection, moving: &Arc<AtomicBool>) -> Result<(), Fault> {
    let moving = Arc::clone(moving);
    connection
        .authorizer(Some(move |context: AuthContext<'_>| {
            let ends = matches!(context.action, AuthAction::Transaction { operation: _ });
            if ends && moving.load(Ordering::SeqCst) {
                Authorization::Deny
            } else {
                Authorization::Allow
            }
        }))
        .map_err(|error| fault(&error))
}

/// Applies each of `moves` past the version, as [`forward`] says, on a connection with `foreign_keys = OFF`, setting `moving` while each move's text runs.
fn applied(
    connection: &mut Connection,
    moves: &[&str],
    moving: &AtomicBool,
) -> Result<Moved, Fault> {
    let given = version_of(moves);
    let mut found = None;
    loop {
        let transaction = write(connection).map_err(|error| fault(&error))?;
        let now = version(&transaction)?;
        let first = *found.get_or_insert(now);
        if now > given {
            return Err(Fault::Newer {
                found: now,
                moves: given,
            });
        }
        let Some(step) = usize::try_from(now).ok().and_then(|now| moves.get(now)) else {
            transaction.commit().map_err(|error| fault(&error))?;
            return Ok(Moved {
                found: first,
                left: now,
            });
        };
        moving.store(true, Ordering::SeqCst);
        let ran = transaction.execute_batch(step);
        moving.store(false, Ordering::SeqCst);
        ran.map_err(|error| unmoved(&error, now))?;
        let dangling: Option<String> = transaction
            .query_row("PRAGMA foreign_key_check", [], |row| row.get(0))
            .optional()
            .map_err(|error| unmoved(&error, now))?;
        if let Some(table) = dangling {
            return Err(Fault::Dangling { at: now, table });
        }
        transaction
            .pragma_update(None, "user_version", now + 1)
            .map_err(|error| unmoved(&error, now))?;
        transaction.commit().map_err(|error| unmoved(&error, now))?;
    }
}
