// SPDX-License-Identifier: Apache-2.0
//! runs' tables in a SQLite database, read through `kinegraph-sqlite`, the one crate that names SQLite's library: the move that makes them, and [`Tables`], the adapter of the port that keeps the runs of each space.
//!
//! **The move.** [`MAKE_TABLES`] makes runs' four tables, each `STRICT`, so that a column holds values of its own type alone, and each named `runs_` and then what it holds. A host puts it in the one list of moves that it hands `kinegraph-sqlite`'s `forward`, and hands [`Tables::new`] a connection to a database that the list has moved; the adapter makes no table itself. Like every move, it begins and ends no transaction, since `forward` refuses a move that does.
//!
//! - `runs_records` holds each run kept, by its space and its id: the digest of the revision that it runs, its record's number, from 1 to 2⁶³ − 1, and whether a write ended it.
//! - `runs_keys` holds each start's key, by its space, its workflow and the key, with the run that it names. A start with no key has no row here. Its reference to the run is checked as the transaction commits, so that a start finds the run that its key names before it keeps its own.
//! - `runs_started` holds the `started` of each run that has not ended, by its space and its id, written as the format writes an occurrence, with the instant at which the start was taken: together, the run's first occurrence. The write that ends the run takes its row away; its key stays.
//! - `runs_parts` holds each part of a record, by its space, its run, its kind and its name, with its place, the record's number at the write that last changed it, and its text.
//!
//! **What the tables hold.** Their types, `CHECK`s and keys refuse a value of another type than its column's, a record's number or a part's `changed` outside 1 to 2⁶³ − 1, an ended mark other than 0 or 1, a digest not of deployments §1's form, an empty key, a key, a `started` or a part of no run kept, a NULL in any column, and a second row of one key, and nothing more. A `started` only for a run that has not ended is made by the adapter's writes alone. A record's number not below its parts' `changed` is kept by `RecordWrite::of`, which makes a write of a record with the `changed` that the record gives each part: the adapter keeps a write as it is given.
//!
//! **The calls.** Each call is the statements below on the one connection, which the calls take in turn; `n` is the number of parts that a write carries. The work is done before the future is returned, so each future is ready at once; that work blocks the thread that calls, for as long as SQLite runs, waits its busy time, or another call holds the connection, and on which thread it runs is the host's to decide.
//!
//! - [`KeptRuns::named`]: one statement, the key's row.
//! - [`KeptRuns::start`]: one transaction that takes the write lock at its start. Where the start has a key, it is kept first, by one `INSERT … ON CONFLICT DO NOTHING`, which makes finding the run that the key names and keeping the start one step; where it was not kept, the run that the key names is read and the transaction rolled back, four statements in all. Otherwise the run, its `started` and its `n` parts are kept: `n + 5` statements with a key, `n + 4` with none, each counting its begin and its commit.
//! - [`KeptRuns::write`]: one transaction that takes the write lock at its start: the run's number and ended mark; then, where the write's number is greater than the record's and the run has not ended, each part where its `changed` is greater than the one held, the number, and, where the write ends the run, the removal of its `started`. `n + 4` statements, `n + 6` for the one that ends the run, which marks it ended too, and three where the run is not kept, where the write's number is not greater than the record's, which changes nothing, or where the run has ended.
//! - [`KeptRuns::parts`]: one transaction that reads one state of the database: the record's number, and, where `after` is below it, its parts. Four statements, three where `after` is not below the number or no run is kept.
//!
//! Parts are given in the order of their kinds, then of their places, then of their names, each compared as SQLite's `BINARY` collation compares texts, byte by byte; the database's texts are UTF-8, SQLite's own encoding for a new database, which `kinegraph-sqlite` does not change. A start whose key names a run keeps nothing; one whose run's id is kept already in the space is refused by `runs_records`' key, and answered [`NotKept::Unavailable`], with nothing kept. A start, or a write numbered greater than the record's of a run that has not ended, whose number or a part's `changed` is past 2⁶³ − 1, which SQLite's whole numbers do not reach, is unavailable too, with nothing kept; an `after` past it holds no part.
//!
//! A call answers [`NotRead::Unreadable`], or [`NotKept::Unreadable`] where a start or a write reads it, where what the database holds cannot be read back as it was kept, and nothing that the call read is given: a row, such as a text that is not UTF-8, a value of another type than its column's, a number or a `changed` below 1, or an ended mark other than 0 or 1; a table or a column that is gone, from the first call that meets it and each after; or a damaged page or a file that is no database. Where SQLite fails it otherwise, as where another connection holds the database past the connection's busy time, it answers [`NotRead::Unavailable`], or [`NotKept::Unavailable`], and nothing of it is kept. The adapter never panics on a row, and writes none that it cannot read. What another tool writes is outside what the port promises.
//!
//! **The store's module.** `store` holds every statement of these tables. Beside the port's calls it gives the crate four functions over a transaction that a caller has begun, which its head lists, and which the module of the local runner's own port calls in its one transaction of a step, so that it writes and reads none of these tables itself.

mod store;

use std::future::{Future, ready};
use std::num::NonZeroU64;
use std::sync::{Mutex, MutexGuard};

use access::Space;
use graphs::WorkflowName;
use kept_runs::{Keep, KeptParts, KeptRuns, KeptStart, NotKept, NotRead};
use runs::record::RecordWrite;
use runs::{RunId, StartKey};
use sqlite::Connection;

/// runs' move: the text of the statements that make its four tables and the index of its parts' order, as the crate's head describes them.
pub const MAKE_TABLES: &str = "
CREATE TABLE runs_records (
    space TEXT NOT NULL,
    run TEXT NOT NULL,
    digest TEXT NOT NULL CHECK (
        length(digest) = 71
        AND length(CAST(digest AS BLOB)) = 71
        AND substr(digest, 1, 7) = 'sha256:'
        AND substr(digest, 8) NOT GLOB '*[^0-9a-f]*'
    ),
    number INTEGER NOT NULL CHECK (number >= 1),
    ended INTEGER NOT NULL CHECK (ended IN (0, 1)),
    PRIMARY KEY (space, run)
) STRICT;

CREATE TABLE runs_keys (
    space TEXT NOT NULL,
    workflow TEXT NOT NULL,
    key TEXT NOT NULL CHECK (length(CAST(key AS BLOB)) >= 1),
    run TEXT NOT NULL,
    PRIMARY KEY (space, workflow, key),
    FOREIGN KEY (space, run) REFERENCES runs_records (space, run) DEFERRABLE INITIALLY DEFERRED
) STRICT;

CREATE TABLE runs_started (
    space TEXT NOT NULL,
    run TEXT NOT NULL,
    started TEXT NOT NULL,
    at TEXT NOT NULL,
    PRIMARY KEY (space, run),
    FOREIGN KEY (space, run) REFERENCES runs_records (space, run)
) STRICT;

CREATE TABLE runs_parts (
    space TEXT NOT NULL,
    run TEXT NOT NULL,
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    place TEXT NOT NULL,
    changed INTEGER NOT NULL CHECK (changed >= 1),
    text TEXT NOT NULL,
    PRIMARY KEY (space, run, kind, name),
    FOREIGN KEY (space, run) REFERENCES runs_records (space, run)
) STRICT;

CREATE INDEX runs_parts_in_order ON runs_parts (space, run, kind, place, name);
";

/// runs' tables in one SQLite database, through one connection that the calls take in turn: the adapter of [`KeptRuns`].
#[derive(Debug)]
pub struct Tables {
    /// The connection to the database, which one call holds at a time.
    connection: Mutex<Connection>,
}

impl Tables {
    /// Returns the adapter over `connection`, to a database that [`MAKE_TABLES`] has moved.
    ///
    /// `connection` is one that `sqlite::make` or `sqlite::open` gave, to a file in the write-ahead log, with its busy time and `foreign_keys = ON`; or one that `sqlite::memory` gave, to a database in memory, with `foreign_keys = ON` alone. The calls are written for such a one: on a file in the rollback journal, a start or a write would stop the reads of other connections, and with foreign keys off, the tables would take a key, a `started` or a part of no run kept.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_runs_sqlite::{MAKE_TABLES, Tables};
    /// use sqlite::{forward, memory};
    ///
    /// let mut connection = memory()?;
    /// forward(&mut connection, &[MAKE_TABLES])?;
    /// let tables = Tables::new(connection);
    /// # Ok::<(), sqlite::Fault>(())
    /// ```
    #[must_use]
    pub fn new(connection: Connection) -> Self {
        Self {
            connection: Mutex::new(connection),
        }
    }

    /// Returns the connection, once no other call holds it, or [`NotRead::Unavailable`] where a call that held it panicked.
    fn connection(&self) -> Result<MutexGuard<'_, Connection>, NotRead> {
        self.connection.lock().map_err(|_| NotRead::Unavailable)
    }
}

impl KeptRuns for Tables {
    fn named(
        &self,
        space: &Space,
        workflow: &WorkflowName,
        key: &StartKey,
    ) -> impl Future<Output = Result<Option<RunId>, NotRead>> + Send {
        ready(
            self.connection()
                .and_then(|connection| store::named(&connection, space, workflow, key)),
        )
    }

    fn start(
        &self,
        space: &Space,
        start: &KeptStart,
    ) -> impl Future<Output = Result<Keep, NotKept>> + Send {
        ready(match self.connection() {
            Ok(mut connection) => store::start(&mut connection, space, start),
            Err(not_read) => Err(store::not_kept(not_read)),
        })
    }

    fn parts(
        &self,
        space: &Space,
        run: &RunId,
        after: Option<NonZeroU64>,
    ) -> impl Future<Output = Result<Option<KeptParts>, NotRead>> + Send {
        ready(
            self.connection()
                .and_then(|mut connection| store::parts(&mut connection, space, run, after)),
        )
    }

    fn write(
        &self,
        space: &Space,
        run: &RunId,
        write: &RecordWrite,
    ) -> impl Future<Output = Result<(), NotKept>> + Send {
        ready(match self.connection() {
            Ok(mut connection) => store::write(&mut connection, space, run, write),
            Err(not_read) => Err(store::not_kept(not_read)),
        })
    }
}
