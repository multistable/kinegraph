// SPDX-License-Identifier: Apache-2.0
//! The one crate that names SQLite's library: a database opened with its settings, its version and the moves that take it forward, and its two transactions.
//!
//! A crate that reaches SQLite reads it through this one, and names no other crate of it; which crates may read this one, the architecture skill says (`references/layers.md`, question 3). [`Connection`], [`Transaction`], [`Error`] and the rest are the library's own types, given again under this crate's name, and none is made again here.
//!
//! **Opening.** [`make`] opens the file at a path, and makes it where it is missing, with the folders above it; [`open`] opens a file that is there and makes none; [`memory`] opens a database in memory, which is lost with its connection; [`SharedMemory`] names one that the connections of the process that open it by its name share, as a store's adapters do, each with a connection of its own. A connection to a file takes its busy time first, so that whatever it waits for, it waits that long; then the write-ahead log, in which a writer does not stop a reader; then `synchronous = FULL`, so that a commit is answered once it is written to the log and flushed; then `foreign_keys = ON`. Each setting is read back, and a connection that holds another value is refused: a commit on it might be answered before it is kept. A connection in memory takes `foreign_keys = ON` alone, and one to a shared database in memory its busy time first and then `foreign_keys = ON`. [`open_unsettled`] opens a file that is there as [`open`] opens one and gives the connection its busy time alone, so that a file read through it stays in the journal that it was in, and [`version_in`] reads the version through such a connection.
//!
//! **The version.** A database's version is SQLite's `user_version`: the whole number that SQLite keeps in the database file's header, which no table holds. It is the count of moves applied to the database, so a database that no move has touched, a new one among them, is at 0. [`forward`] is given every move in their one order, each the text of its statements, and the version says how many of them the database holds: it applies each move past the version, in order, each with the version's step to the next in one transaction, and then the version is the count of moves given, which [`version_of`] gives, the one place that counts them. Nothing else writes the version. A move carries no number of its own: its place in the list is its number. So:
//!
//! - a move is made whole or not at all, with its step of the version, and a database is never between two versions;
//! - each transaction takes the write lock at its start and reads the version inside it, so two that move one database at once apply each move once, and one that is stopped leaves a version from which the next goes on;
//! - a version past the moves given, which a later list wrote, is refused, and so is a version below 0, which no move writes; neither is changed.
//!
//! **Transactions.** [`write()`] begins a transaction that takes the write lock at its start, so that what it reads stays as it read it until it commits, and no other connection writes in between: a comparison and the write that rests on it are one step. [`read`] begins one that reads one state of the database throughout, while others write.
//!
//! What fails as a database is opened, or its version read or moved, is a [`Fault`], in SQLite's terms. What fails in a transaction is SQLite's own [`Error`]: [`fault()`] gives the [`Fault`] that one is, for a caller that answers it as an opening's fault, and [`unreadable`] says, in any other transaction, whether one says that what the database holds cannot be read back as it was kept.

mod fault;
mod moving;
mod opening;
mod shared;
mod unreadable;

pub use rusqlite::{Connection, Error, ErrorCode, OptionalExtension, Transaction, params};

pub use crate::fault::{Fault, fault};
pub use crate::moving::{Moved, forward, version, version_of};
pub use crate::opening::{make, memory, open, open_unsettled, version_in};
pub use crate::shared::SharedMemory;
pub use crate::unreadable::unreadable;

use rusqlite::TransactionBehavior;

/// Begins a transaction on `connection` that takes the database's write lock at its start, waiting the connection's busy time for it.
///
/// What it reads stays as it read it until it commits or rolls back, since no other connection writes meanwhile: a comparison and the write that rests on it are one step. It rolls back where it is dropped.
///
/// # Errors
///
/// SQLite's own: [`ErrorCode::DatabaseBusy`] where another connection held the write lock for longer than the busy time.
pub fn write(connection: &mut Connection) -> Result<Transaction<'_>, Error> {
    connection.transaction_with_behavior(TransactionBehavior::Immediate)
}

/// Begins a transaction on `connection` that reads one state of the database throughout: the state that its first read finds, whatever other connections write meanwhile.
///
/// The transaction can write too, but a write in it after another connection has committed is refused at once, [`ErrorCode::DatabaseBusy`] with no wait, since the state that it reads is no longer the last: a write that rests on what was read begins with [`write()`].
///
/// # Errors
///
/// SQLite's own.
pub fn read(connection: &mut Connection) -> Result<Transaction<'_>, Error> {
    connection.transaction_with_behavior(TransactionBehavior::Deferred)
}
