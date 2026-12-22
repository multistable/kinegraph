// SPDX-License-Identifier: Apache-2.0
//! A database's version, SQLite's `user_version`, and the moves that take it forward: each move whole, with the version's step, in one transaction that takes the write lock at its start.

use rusqlite::{Connection, TransactionBehavior};

use crate::fault::{Fault, fault};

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

/// Applies to the database that `connection` reaches each of `moves` past its version, in order, and returns the version that it found and the version that it left: the count of `moves`.
///
/// `moves` is every move, in their one order, each the text of its statements: the version is how many of them the database holds. Each move is applied with the version's step to the next in one transaction, which takes the write lock at its start and reads the version inside it. So a move is made whole or not at all, two that move one database at once apply each move once, and one that is stopped leaves a version from which the next goes on. A database at the count of `moves` is left as it is.
///
/// A move's text begins and ends no transaction and writes no version, since `forward` does both: one that ends its transaction, by `COMMIT`, `END` or `ROLLBACK`, fails, and may leave part of itself made.
///
/// # Errors
///
/// [`Fault::Newer`] where the version is past the count of `moves`, and [`Fault::BelowZero`] where it is below 0: the database is left as it is. A move that SQLite refuses is [`Fault::Failed`], and the database is left at the version before it. Otherwise as SQLite fails ([`Fault::Busy`] where another connection held the write lock for longer than the busy time, and the rest).
pub fn forward(connection: &mut Connection, moves: &[&str]) -> Result<Moved, Fault> {
    let given = u32::try_from(moves.len()).unwrap_or(u32::MAX);
    let mut found = None;
    loop {
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| fault(&error))?;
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
        transaction
            .execute_batch(step)
            .map_err(|error| fault(&error))?;
        transaction
            .pragma_update(None, "user_version", now + 1)
            .map_err(|error| fault(&error))?;
        transaction.commit().map_err(|error| fault(&error))?;
    }
}
