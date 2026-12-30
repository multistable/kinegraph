// SPDX-License-Identifier: Apache-2.0
//! The one crate that names Postgres's library: where a database is, as typed values; a pool of its connections; what stands where a store would be, a store's version and the moves that take it forward; and its transactions.
//!
//! A crate that reaches Postgres reads it through this one, and names no other crate of it; which crates may read this one, the architecture skill says (`references/layers.md`, question 3). [`Error`], [`Row`], [`ToSql`] and [`Type`] are the driver's own types, given again under this crate's name, and none is made again here.
//!
//! **Where the database is.** A [`Database`] holds the user, the host, the port and the database's name, whether a connection is encrypted, the file of the password, the store's [`Schema`], how many connections a pool holds and how long one call may take. No text of an address is read here.
//!
//! **Connections.** [`Pool::new`] makes a pool of at most that many connections and opens none, so it needs no runtime: each is made as it is first taken, on the runtime that takes it, and the password is read from its file at that moment, each time, and kept by no one. A connection that is [`Encryption::Verified`] is encrypted or refused: the database's certificate and its name are verified, through rustls with ring's provider named in the store's own configuration, against the certificates of a file or the machine's, and a database that offers no encryption is refused before anything is sent to it in plain. [`Pool::take`] waits for a free connection, or makes one, within the limit of a call; one that its driver has found closed is not handed out again, another made in its place. A [`Connection`] that a call failed because it is lost, or on which a transaction was begun and not ended, never goes back to the pool; and no statement is ever sent a second time by this crate.
//!
//! **Transactions.** [`Connection::write`] and [`Connection::read`] begin a transaction under an isolation that its `BEGIN` states. A write's is Postgres's default, `READ COMMITTED`: each statement sees what was committed before it began. A read's is `REPEATABLE READ`: every statement of it sees the rows of the database as they stood when its first statement began, whatever others commit meanwhile, and it never has a serialization conflict with another transaction (`40001`), since it writes nothing. It can be ended as a deadlock where it waits on a change of a whole table while it holds another; and what it sees of a table that another changes whole, [`Connection::read`] says. A transaction takes its connection and gives it back only where it ends well, so no second transaction can begin on a connection whose first is open. What two callers at once may and may not do is held by the locks that they take, rows' and tables', never by this crate, which takes no lock of a whole database as SQLite's write does. A [`Transaction`]'s call sends its [`Statement`]s together, `BEGIN` with the first and `COMMIT` with the last, and reads their answers together: one round trip for each call. Each statement is the driver's typed call on the unnamed statement, so none is prepared. A statement names each table with its schema, as [`Schema::table`] writes it, so that nothing rests on a session's settings.
//!
//! **What a session may write.** The statements that go with a `BEGIN` do not wait for its answer: where the database refuses it, as where a cancel meets it, each statement after it runs all the same, in a transaction of its own, and what it wrote would stay. So a session is asked, as its connection is made, that a transaction read only where nothing says that it writes (`default_transaction_read_only`), and the `BEGIN` of a write and of a move say that they write. After a `BEGIN` that is refused, each statement that writes a row or changes a table is refused too, but for a table that is temporary, so nothing of the call is kept. The ask goes in the startup parameter `options`, which whatever stands between this side and the database must hand on: where it is not applied, this guard is absent, and nothing else changes, since each `BEGIN` states what it does; where it is refused, no connection is made.
//!
//! **The limit of a call.** Each call to the database, a take and each call of a transaction, is given up as [`Fault::Waited`] once the pool's limit has passed, and its connection is closed; what a take took is counted in the first call after it. So that the database ends what this side has given up, and answers a wait on a lock on the connection that asked, a transaction's `BEGIN` sets two limits of the database's own for the transaction alone, each nine tenths of the pool's: of one statement, and of the wait for the transaction's next call. The database counts a statement's limit from where the statement begins, and this side a call's from where the call does, what the take took among it: so a wait on a lock that began within the first tenth of the call is refused on its connection, which is used again, and one that began later is given up as [`Fault::Waited`]. A call that was given up may go on in the database, for as many statements as it holds, each within that limit of one, and holds its locks until it is done. Neither limit ends a commit that has begun, nor a session whose client vanished with a call half sent. A move has no limit, since it takes as long as what the store holds asks.
//!
//! **What a commit answers.** [`Transaction::commit`] answers the transaction as committed, or why it is not as a [`NotCommitted`]: [`NotCommitted::Never`] where nothing of it is or ever will be committed, each statement being as the doc of [`Statement`] asks, and [`NotCommitted::Unsettled`] where `COMMIT` was sent and no answer says what became of it.
//!
//! **The version.** A store's version is the one row of the table `store_version` in its schema: the count of moves applied to it, so a store that no move has touched is at 0. [`found`] says what stands where a store would be, as a [`Found`]. [`forward`] is given every move in their one order, each the text of its statements, and the version says how many of them the store holds: it applies each move past the version, in order, each with the version's step to the next in one transaction, and then the version is the count of moves given, which [`version_of`] gives. Nothing else writes the version. So:
//!
//! - a move is made whole or not at all, with its step of the version, since Postgres makes and changes tables inside a transaction, and a store is never between two versions;
//! - each transaction takes a lock of its own, named by the schema, first, and reads the version inside it, so two that move one store at once apply each move once, and one that is stopped leaves a version from which the next goes on;
//! - a version past the moves given, which a later list wrote, is refused, and so is a schema that holds tables and no version; neither is changed.
//!
//! What fails is a [`Fault`], in Postgres's terms; [`fault()`] gives the one that a driver's [`Error`] is, as of a value read from a [`Row`].

mod database;
mod fault;
mod moving;
mod pool;
mod transaction;

pub use tokio_postgres::types::{ToSql, Type};
pub use tokio_postgres::{Error, Row};

pub use crate::database::{Database, Encryption, Roots, Schema};
pub use crate::fault::{Fault, NotCommitted, Unverified, fault};
pub use crate::moving::{Found, Moved, forward, found, version_of};
pub use crate::pool::Pool;
pub use crate::transaction::{Connection, Statement, Transaction};
