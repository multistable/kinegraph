// SPDX-License-Identifier: Apache-2.0
//! runs' tables in a SQLite database, read through `kinegraph-sqlite`, the one crate that names SQLite's library: the two moves that make them, and [`Tables`], the adapter of the port that keeps the runs of each space, of the local runner's own port, which keeps what a live run goes on from, and of the port by which the Temporal runner reads back the starts that were written and lists the starts of pending runs; and what a server writes and reads of the store's runner, the second before the store is opened with its settings.
//!
//! **The moves.** [`MAKE_TABLES`] makes runs' tables, each `STRICT`, so that a column holds values of its own type alone, and each named `runs_` and then what it holds; [`MAKE_RUNNER_TABLE`], the move after it, makes `runs_runner`. Each is a move as `kinegraph-sqlite`'s `forward` takes one, and [`Tables::new`] is handed a connection to a database that both have moved; the adapter makes no table itself. Like every move, each begins and ends no transaction, since `forward` refuses a move that does.
//!
//! - `runs_records` holds each run kept, by its space and its id: the digest of the revision that it runs, its record's number, from 1 to 2⁶³ − 1, and whether a write ended it.
//! - `runs_keys` holds each start's key, by its space, its workflow and the key, with the run that it names. A start with no key has no row here. Its reference to the run is checked as the transaction commits, so that a start finds the run that its key names before it keeps its own.
//! - `runs_started` holds the `started` of each run that has not ended, by its space and its id, written as the format writes an occurrence, with the instant at which the start was taken: together, the run's first occurrence. The write that ends the run takes its row away; its key stays.
//! - `runs_parts` holds each part of a record, by its space, its run, its kind and its name, with its place, the record's number at the write that last changed it, and its text.
//! - `runs_occurrences` holds each occurrence of a live run recorded after its start's `started`, by its space, its run and its number, from 2, with the instant at which it was recorded and its text, each as the format writes it.
//! - `runs_progress` holds, of each live run that was stepped or given an occurrence, the number of the last occurrence that was taken and of the last that was given one; a live run with no row has taken none and been given only the start's `started`.
//! - `runs_attempts` holds each attempt that a step opened, by its space and its key, with its run, its kind and its version, its ready instant, which is its `not_before`, the instant at which it was handed out, NULL until it is, whether it ended, the limit that it passes first, `wait`, `lost` or `deadline`, with its instant, as the port's `FirstLimit` gives them, and its text as the format writes an attempt, NULL once its run has ended.
//! - `runs_timers` holds each timer of a live run that is set and has not fired, by its space, its run and its key, with its instant.
//! - `runs_runner` holds the store's runner, at most one row, under the key `store`, which is 1, and with no rowid, so that a NULL key is refused and not made a number: its word, as `runner.kind` writes it (settings §2). [`MAKE_RUNNER_TABLE`] writes `local` into a store that keeps a run, any row of `runs_records`, ended or not, since until the move only the local runner served a store; into one that keeps none, it writes nothing, and the first server that serves it writes its runner.
//!
//! An attempt's ready instant and its first limit's instant, and a timer's instant, are written with nine digits of a fraction of a second, so that every such text has one width and two compare byte by byte as their instants do; every other instant is kept as the format writes it. Each index serves the statements of one call or one function: `runs_parts_in_order` those of [`KeptRuns::parts`], `runs_attempts_waiting` those of [`KeptLiveRuns::ready_attempts`], `runs_attempts_of_a_run` the clearing of a run's attempts' texts as it ends, `runs_attempts_by_first_limit` those of [`KeptLiveRuns::limits`], and `runs_timers_in_order` those of [`KeptLiveRuns::timers`].
//!
//! **What the tables hold.** Their types, `CHECK`s and keys refuse a value of another type than its column's, a record's number or a part's `changed` outside 1 to 2⁶³ − 1, an ended mark other than 0 or 1, a digest not of deployments §1's form, an empty key, a key, a `started`, a part, an occurrence, a progress, an attempt or a timer of no run kept, an occurrence numbered below 2, a progress that took fewer than none, gave fewer than 1 or took more than it gave, an attempt's ready instant, its first limit's instant or a timer's instant that is not 30 characters of one byte each, a first limit other than `wait`, `lost` and `deadline`, a NULL in any column but an attempt's `handed_out_at` and its text, a second row of one key, and a key of the store's runner other than 1, and nothing more. The runner's word is not checked: a word that this build does not know is another runner's, a runner that a later build serves, so the table keeps it. A `started`, an occurrence, a progress and a timer only for a run that has not ended, and an attempt's text exactly while its run has not ended, are made by the adapter's writes alone: every way a run ends passes through the store's one end of a run, which clears them in the transaction that ends it. A record's number not below its parts' `changed` is kept by `RecordWrite::of`, which makes a write of a record with the `changed` that the record gives each part: the adapter keeps a write as it is given.
//!
//! **The calls.** Each call is the statements below on the one connection, which the calls take in turn; `n` is the number of parts that a write carries. The work is done before the future is returned, so each future is ready at once; that work blocks the thread that calls, for as long as SQLite runs, waits its busy time, or another call holds the connection, and on which thread it runs is the host's to decide.
//!
//! - [`KeptRuns::named`]: one statement, the key's row.
//! - [`KeptRuns::start`]: one transaction that takes the write lock at its start. Where the start has a key, it is kept first, by one `INSERT … ON CONFLICT DO NOTHING`, which finds the run that the key names and keeps the start in one statement; where it was not kept, the run that the key names is read and the transaction rolled back, four statements in all. Otherwise the run, its `started` and its `n` parts are kept: `n + 5` statements with a key, `n + 4` with none, each counting its begin and its commit.
//! - [`KeptRuns::write`]: one transaction that takes the write lock at its start: the run's number and ended mark; then, where the write's number is greater than the record's and the run has not ended, each part where its `changed` is greater than the one held, the number, and, where the write ends the run, its end: its ended mark, the removal of its `started`, and the four statements that clear what it went on from, its occurrences, its timers, its progress and its attempts' texts. `n + 4` statements, `n + 10` for the one that ends the run, and three where the run is not kept, where the write's number is not greater than the record's, which changes nothing, or where the run has ended.
//! - [`KeptRuns::parts`]: one transaction that reads one state of the database: the record's number, and, where `after` is below it, its parts. Four statements, three where `after` is not below the number or no run is kept.
//! - [`KeptStarts::written`]: one transaction that reads one state of the database: the run's digest and ended mark, and, of a live run, its `started` with the instant of its start; four statements, three where no live run of that id is kept.
//! - [`KeptStarts::pending`]: one statement, the `started` rows of the runs that have not ended, each read with its record by its key, of those with no record or with one numbered 1 or below, of which all but those numbered 1 are answered as unreadable; sorted by their instants as the module of the store says, since an instant kept as the format writes it does not compare as its text does.
//! - [`KeptLiveRuns::step`]: one transaction that takes the write lock at its start: the run's digest and ended mark; its progress; the record's write as `KeptRuns::write` makes it, its number and ended mark, each part and the number; an `INSERT` for each of the `a` attempts, each with its wait as its first limit, and `t` timers that the step writes, and, for each of the `s` settlements that it records for want of a runner, three: the progress, the occurrence and the progress; then the progress; where the write ends the run, its end, six statements as above; and the commit. `n + a + t + 3s + 7` statements, `n + a + t + 3s + 13` for the step that ends the run, and fewer for one that is refused.
//! - [`KeptLiveRuns::hand_out`]: one transaction that takes the write lock at its start: the run's digest and ended mark, the attempt's marks, the record's write, the attempt's mark of its hand-out with the first limit that the hand-out carries, and the commit; `n + 7` statements.
//! - [`KeptLiveRuns::record_settled`]: one transaction that takes the write lock at its start: the attempt's marks, the run's digest and ended mark, its progress, the occurrence, the progress, the attempt's end, and the commit; eight statements.
//! - [`KeptLiveRuns::record_fired`]: one transaction that takes the write lock at its start: the run's digest and ended mark, the timer's removal, the run's progress, the occurrence, the progress, and the commit; seven statements.
//! - [`KeptLiveRuns::record_message`]: one transaction that takes the write lock at its start: the run's digest and ended mark, the run's progress, the occurrence, the progress, and the commit; six statements.
//! - [`KeptLiveRuns::live`]: one transaction that reads one state of the database: the runs that have not ended and every run's progress; four statements.
//! - [`KeptLiveRuns::occurrences`]: one transaction that reads one state of the database: the run's digest and ended mark, and, of a live run, its `started`, its later occurrences and its progress; six statements, three where no live run of that id is kept.
//! - [`KeptLiveRuns::timers`]: one transaction that reads one state of the database: the timers whose instant came, and the first instant after them; four statements.
//! - [`KeptLiveRuns::ready_attempts`]: one transaction that reads one state of the database: the waiting attempts of live runs of the space that are not left out, whose ready instant came, by their ready instants and then their keys, read row by row until `at_most` of the kinds asked for are found; and, read so too until one is found, the first after them; four statements.
//! - [`KeptLiveRuns::attempt`]: one statement, the attempt's row.
//! - [`KeptLiveRuns::beat`]: one transaction that takes the write lock at its start: the attempt's row, with its marks, its text and its first limit; and, where the beat is kept, the first limit that the port's `FirstLimit::beaten` gives for it, and the commit; four statements, three where it is refused.
//! - [`KeptLiveRuns::limits`]: one transaction that reads one state of the database: the attempts that have not ended, of runs that have not ended, whose first limit came, by its instant, then their keys, then their spaces, and the first instant after them; four statements.
//! - [`Tables::runner_written`]: one transaction that takes the write lock at its start: the runner's row where none is, the row, and the commit; four statements.
//! - [`runner_read`]: one transaction that reads one state of the database and writes nothing: whether `runs_runner` is there, and its row where it is; where none is read, whether `runs_records` is there, and whether it holds a row; and its end; four statements where a word is written in `runs_runner`, or where neither table is there, five where `runs_records` is there and `runs_runner` is not, and six where `runs_runner` holds no row.
//!
//! Parts are given in the order of their kinds, then of their places, then of their names, each compared as SQLite's `BINARY` collation compares texts, byte by byte; the database's texts are UTF-8, SQLite's own encoding for a new database, which `kinegraph-sqlite` does not change. A start whose key names a run keeps nothing; one whose run's id is kept already in the space is refused by `runs_records`' key, and answered [`NotKept::Unavailable`], with nothing kept. A start, or a write numbered greater than the record's of a run that has not ended, whose number or a part's `changed` is past 2⁶³ − 1, which SQLite's whole numbers do not reach, is unavailable too, with nothing kept; an `after` past it holds no part.
//!
//! A call answers [`NotRead::Unreadable`], or the `Unreadable` of its own refusal where a write reads it, where what the database holds cannot be read back as it was kept, and nothing that the call read is given: a row, such as a text that is not UTF-8, a value of another type than its column's, a number or a `changed` below 1, an ended mark other than 0 or 1, a first limit that is none of the three, a text that is not an occurrence or an attempt as the format writes one, a start's first occurrence that is no `started`, or none of a live run, a start with no record of its run, or with one numbered below 1, which the starts of pending runs read too, a space that is not written as a space is, or an instant that is not one; a table or a column that is gone, from the first call that meets it and each after; or a damaged page or a file that is no database. The starts of pending runs are read from the table of the starts alone, so a live run numbered 1 whose `started` is gone is not among them, and what its start was kept with is unreadable. Where SQLite fails it otherwise, as where another connection holds the database past the connection's busy time, it answers [`NotRead::Unavailable`], or the `Unavailable` of its own refusal, and nothing of it is kept. The adapter never panics on a row, and writes none that it cannot read. What another tool writes is outside what the port promises. `Tables::runner_written` and [`runner_read`] answer what SQLite meets as the `Fault` that `sqlite::fault` gives, which the host refuses as a store's opening is refused; a runner's word that is not UTF-8 is a word that this build does not know.
//!
//! **The three modules.** `store` holds every statement of the tables of the records, the keys, the starts' `started` and the parts, those of [`KeptStarts`] among them, `live` every statement of the tables of the occurrences, the progress, the attempts and the timers, and `runner` every statement of the table of the store's runner, which no other module names. `live` reads and writes the store's tables only through the functions over a transaction that the store's head lists, in its own transaction of a call; and the store makes one call into `live`, its clearing of a run, from its one end of a run. A run's end touches the tables of both, which is why one crate gives the port that keeps the runs and the local runner's own port over one connection.

mod live;
mod runner;
mod store;

use std::future::{Future, ready};
use std::num::NonZeroU64;
use std::sync::{Mutex, MutexGuard};

use access::Space;
use graphs::WorkflowName;
#[cfg(doc)]
use kept_live_runs::KeptLiveRuns;
use kept_runs::{Keep, KeptParts, KeptRuns, KeptStart, NotKept, NotRead};
use kept_starts::{KeptStarts, Pending, Written};
use runs::record::RecordWrite;
use runs::{RunId, ServerRunner, StartKey, Whose};
use sqlite::{Connection, Fault};

/// runs' move: the text of the statements that make its tables and their indexes, as the crate's head describes them.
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

CREATE TABLE runs_occurrences (
    space TEXT NOT NULL,
    run TEXT NOT NULL,
    number INTEGER NOT NULL CHECK (number >= 2),
    at TEXT NOT NULL,
    occurrence TEXT NOT NULL,
    PRIMARY KEY (space, run, number),
    FOREIGN KEY (space, run) REFERENCES runs_records (space, run)
) STRICT;

CREATE TABLE runs_progress (
    space TEXT NOT NULL,
    run TEXT NOT NULL,
    taken INTEGER NOT NULL CHECK (taken >= 0),
    given INTEGER NOT NULL CHECK (given >= 1 AND taken <= given),
    PRIMARY KEY (space, run),
    FOREIGN KEY (space, run) REFERENCES runs_records (space, run)
) STRICT;

CREATE TABLE runs_attempts (
    space TEXT NOT NULL,
    key TEXT NOT NULL,
    run TEXT NOT NULL,
    kind TEXT NOT NULL,
    version TEXT NOT NULL,
    ready_at TEXT NOT NULL CHECK (length(ready_at) = 30 AND length(CAST(ready_at AS BLOB)) = 30),
    handed_out_at TEXT,
    ended INTEGER NOT NULL CHECK (ended IN (0, 1)),
    first_limit TEXT NOT NULL CHECK (first_limit IN ('wait', 'lost', 'deadline')),
    first_limit_at TEXT NOT NULL CHECK (length(first_limit_at) = 30 AND length(CAST(first_limit_at AS BLOB)) = 30),
    attempt TEXT,
    PRIMARY KEY (space, key),
    FOREIGN KEY (space, run) REFERENCES runs_records (space, run)
) STRICT;

CREATE INDEX runs_attempts_waiting ON runs_attempts (space, ready_at, key)
    WHERE handed_out_at IS NULL AND ended = 0 AND attempt IS NOT NULL;

CREATE INDEX runs_attempts_of_a_run ON runs_attempts (space, run);

CREATE INDEX runs_attempts_by_first_limit ON runs_attempts (first_limit_at, key, space)
    WHERE ended = 0 AND attempt IS NOT NULL;

CREATE TABLE runs_timers (
    space TEXT NOT NULL,
    run TEXT NOT NULL,
    key TEXT NOT NULL,
    at TEXT NOT NULL CHECK (length(at) = 30 AND length(CAST(at AS BLOB)) = 30),
    PRIMARY KEY (space, run, key),
    FOREIGN KEY (space, run) REFERENCES runs_records (space, run)
) STRICT;

CREATE INDEX runs_timers_in_order ON runs_timers (at, key, space, run);
";

/// The move of the store's runner, after [`MAKE_TABLES`]: the text of the statements that make `runs_runner` and write `local` into a store that keeps a run, as the crate's head describes it.
pub const MAKE_RUNNER_TABLE: &str = "
CREATE TABLE runs_runner (
    store INTEGER NOT NULL PRIMARY KEY CHECK (store = 1),
    runner TEXT NOT NULL
) STRICT, WITHOUT ROWID;

INSERT INTO runs_runner (store, runner) SELECT 1, 'local' WHERE EXISTS (SELECT 1 FROM runs_records);
";

/// runs' tables in one SQLite database, through one connection that the calls take in turn: the adapter of [`KeptRuns`], of [`KeptLiveRuns`] and of [`KeptStarts`], and the writing of the store's runner.
#[derive(Debug)]
pub struct Tables {
    /// The connection to the database, which one call holds at a time.
    connection: Mutex<Connection>,
}

impl Tables {
    /// Returns the adapter over `connection`, to a database that [`MAKE_TABLES`] and [`MAKE_RUNNER_TABLE`] have moved.
    ///
    /// `connection` is one that `sqlite::make` or `sqlite::open` gave, to a file in the write-ahead log, with its busy time and `foreign_keys = ON`; or one that `sqlite::memory` gave, to a database in memory, with `foreign_keys = ON` alone; or one that `sqlite::SharedMemory` opened, to a database in memory that the connections of one process share by its name, with its busy time and `foreign_keys = ON`, over which no two transactions overlap where every call runs on one thread, as the server's runtime does (`Listening` in `crates/hosts/kinegraph/src/serve.rs`). The calls are written for such a one: on a file in the rollback journal, a start or a write would stop the reads of other connections, and with foreign keys off, the tables would take a row of no run kept, of each kind that the crate's head lists under "What the tables hold".
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_runs_sqlite::{MAKE_RUNNER_TABLE, MAKE_TABLES, Tables};
    /// use sqlite::{forward, memory};
    ///
    /// let mut connection = memory()?;
    /// forward(&mut connection, &[MAKE_TABLES, MAKE_RUNNER_TABLE])?;
    /// let tables = Tables::new(connection);
    /// # Ok::<(), sqlite::Fault>(())
    /// ```
    #[must_use]
    pub fn new(connection: Connection) -> Self {
        Self {
            connection: Mutex::new(connection),
        }
    }

    /// Writes `runner` as the store's runner where none is written, and returns whose the store then is, as a server whose runner is `runner` finds it as it takes its store (local §1, temporal §1): [`Whose::This`] where `runner` is the one written, and [`Whose::Other`] where another is, or a word that this build does not know. Of servers that write their runners at once, the first's is written, and each finds it.
    ///
    /// # Errors
    ///
    /// The [`Fault`] that `sqlite::fault` gives of what SQLite met, as a store's opening is refused for it: among them [`Fault::Busy`] where another holds the store's write lock past the busy time, [`Fault::NotADatabase`] where a page is damaged, and [`Fault::Failed`] where the table is not there, or the connection's lock was let go by a call that panicked.
    pub fn runner_written(&self, runner: ServerRunner) -> Result<Whose, Fault> {
        let mut connection = self.connection.lock().map_err(|_| Fault::Failed {
            said: "a call that held the connection panicked".to_owned(),
        })?;
        runner::runner_written(&mut connection, runner)
    }

    /// Returns the connection, once no other call holds it, or [`NotRead::Unavailable`] where a call that held it panicked.
    fn connection(&self) -> Result<MutexGuard<'_, Connection>, NotRead> {
        self.connection.lock().map_err(|_| NotRead::Unavailable)
    }
}

/// Returns whose the store that `connection` reaches is, as a server whose runner is `runner` finds it before it opens the store with its settings or moves it (local §1, temporal §1): [`Whose::This`] where `runner` is written there, [`Whose::Other`] where another runner is, or a word that this build does not know, and, where none is written, [`Whose::This`] for the local runner and [`Whose::Other`] for the other where the store keeps a run, since such a store was the local runner's; and none where it names no runner and keeps no run, which is nobody's yet. It writes nothing, and reads a database at any version: `runs_runner` and `runs_records` are read only where its schema holds them, so a store that runs' moves have not reached names no runner and keeps no run.
///
/// `connection` is one that `sqlite::open_unsettled` gave, so that a store that is refused stays in the journal that it was in; any connection to the database reads the same.
///
/// # Errors
///
/// The [`Fault`] that `sqlite::fault` gives of what SQLite met, as a store's opening is refused for it: among them [`Fault::Busy`] where another holds the store past the busy time, and [`Fault::NotADatabase`] where a page is damaged or the file is no database.
pub fn runner_read(
    connection: &mut Connection,
    runner: ServerRunner,
) -> Result<Option<Whose>, Fault> {
    runner::runner_read(connection, runner)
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
            Err(not_read) => Err(not_read.into()),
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
            Err(not_read) => Err(not_read.into()),
        })
    }
}

impl KeptStarts for Tables {
    fn written(
        &self,
        space: &Space,
        run: &RunId,
    ) -> impl Future<Output = Result<Option<Written>, NotRead>> + Send {
        ready(
            self.connection()
                .and_then(|mut connection| store::start_written(&mut connection, space, run)),
        )
    }

    fn pending(&self) -> impl Future<Output = Result<Vec<Pending>, NotRead>> + Send {
        ready(
            self.connection()
                .and_then(|connection| store::pending_starts(&connection)),
        )
    }
}
