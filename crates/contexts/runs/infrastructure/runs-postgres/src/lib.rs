// SPDX-License-Identifier: Apache-2.0
//! runs' tables in one schema of a Postgres database, read through `kinegraph-postgres`, the one crate that names Postgres's library: the two moves that make them, and [`Tables`], the adapter of the port that keeps the runs of each space, of the local runner's own port, which keeps what each live run goes on from, and of the port by which the Temporal runner reads back the starts that were written and lists the starts of pending runs; and what a server writes and reads of the store's runner, the second before the store is moved.
//!
//! **The moves.** [`make_tables`] makes runs' first eight tables, each named `runs_` and then what it holds; [`make_runner_table`], the move after it, makes `runs_runner`. A move names each table with its schema, so each is made for one: a host gives both the store's [`Schema`], puts the two texts, in that order, in the one list of moves that it hands [`forward`](postgres::forward), and hands [`Tables::new`] a pool of a database whose schema the list has moved; the adapter makes no table itself. They are the two moves that `kinegraph-runs-sqlite` gives as `MAKE_TABLES` and `MAKE_RUNNER_TABLE`, one for one, and their tables have its tables' names and hold what they hold, so that a list that holds one kind's in the places of the other's has the same count, and a store's version says the same of either kind (versions §3). Neither begins or ends a transaction, since `forward` does.
//!
//! - `runs_records` holds each run kept, by its space and its id: the digest of the revision that it runs, its record's number, from 1 to 2⁶³ − 1, and whether a write ended it.
//! - `runs_keys` holds each start's key, by its space, its workflow and the key's SHA-256, `key_sha256`, with the run that it names. A start with no key has no row here. Its reference to the run is checked as the transaction commits, so that a start finds the run that its key names before it keeps its own.
//! - `runs_started` holds the `started` of each run that has not ended, by its space and its id, written as the format writes an occurrence, with the instant at which the start was taken: together, the run's first occurrence. The write that ends the run takes its row away; its key stays.
//! - `runs_parts` holds each part of a record, by its space, its run, its kind and its name, with its place, the record's number at the write that last changed it, and its text.
//! - `runs_occurrences` holds each occurrence of a live run recorded after its start's `started`, by its space, its run and its number, from 2, with the instant at which it was recorded and its text, each as the format writes it.
//! - `runs_progress` holds, of each live run that was stepped or given an occurrence, the number of the last occurrence that was taken and of the last that was given one; a live run with no row has taken none and been given only the start's `started`.
//! - `runs_attempts` holds each attempt that a step opened, by its space and its key, with its run, its kind and its version, its ready instant, the instant at which it was handed out, null until it is, whether it ended, the limit that it passes first, `wait`, `lost` or `deadline`, with its instant, and its text as the format writes an attempt, null once its run has ended.
//! - `runs_timers` holds each timer of a live run that is set and has not fired, by its space, its run and its key, with its instant.
//! - `runs_runner` holds the store's runner, at most one row, under the key `store`, which is 1: its word, as `runner.kind` writes it (settings §2). [`make_runner_table`] writes `local` into a store that keeps a run, any row of `runs_records`, ended or not, since until the move only the local runner served a store; into one that keeps none, it writes nothing, and the first server that serves it writes its runner. A start that another commits beside the move, after its look at `runs_records`, leaves a store that keeps a run and names no runner, which [`runner_read`] reads as the local runner's.
//!
//! An attempt's ready instant and its first limit's instant, and a timer's instant, are written with nine digits of a fraction of a second, so that every such text has one width and two compare byte by byte as their instants do; every other instant is kept as the format writes it, so the starts of pending runs are sorted by their instants once they are read. The index `runs_parts_in_order` serves the parts in the order in which they are given, and `runs_attempts_of_a_run` the clearing of a run's attempts' texts as it ends; `runs_attempts_waiting`, `runs_attempts_by_first_limit` and `runs_timers_in_order` order the attempts that wait by their ready instants, those that have not ended by their first limits, and the timers by their instants, and serve [`KeptLiveRuns::ready_attempts`], [`KeptLiveRuns::limits`] and [`KeptLiveRuns::timers`].
//!
//! **A start's key is kept as its SHA-256.** Postgres keeps no text that holds U+0000 and no row of an index past 2,704 bytes, and the port keeps a key of any length, so the column holds what `runs::hashed` writes of the key, 64 digits whatever the key is. No call gives a key back; and one who reads the table finds a run by its key with `key_sha256 = encode(sha256(convert_to('order-42', 'UTF8')), 'hex')`, the same digits of the key's UTF-8 bytes.
//!
//! **The database's encoding is UTF-8.** The crate is written for such a database, and promises nothing of a text that a database of another encoding cannot give or take as UTF-8.
//!
//! **What the tables hold.** A column is `text`, `bigint` or `boolean`, none is null but an attempt's `handed_out_at` and its text, and each text of a key, of a reference or of an index has the collation `C`, which compares bytes, whatever collation the database was made with: the port orders a record's parts so, and an index then serves the order. The tables' checks, keys and foreign keys refuse a record's number or a part's `changed` outside 1 to 2⁶³ − 1, whose end is a `bigint`'s own, a digest not of deployments §1's form, a key's SHA-256 that is not 64 lower-case hexadecimal digits, a key, a `started`, a part, an occurrence, a progress, an attempt or a timer of no run kept, an occurrence numbered below 2, a progress that took fewer than none, gave fewer than 1 or took more than it gave, an attempt's ready instant, its first limit's instant or a timer's instant that is not 30 characters of one byte each, a first limit other than `wait`, `lost` and `deadline`, a null in any column but the two, a second row of one key, and a key of the store's runner other than 1; and, of what those admit, nothing but a row that takes more than the 2,704 bytes that a row of an index holds at most, counted once Postgres has compressed its texts, as a long node's id can make one of a part, whose kind, place and name stand in one row of `runs_parts_in_order`, or a long run's id one of the key of `runs_records`. Four things their types leave no way to write: a value of another type than its column's, an ended mark other than true and false, a text that is not UTF-8, and a text that holds U+0000. The database refuses the last (`22021`) wherever it is given it, and a row past an index's bound (`54000`): a call that writes either keeps nothing and is unavailable. Of the texts that a runner's start, its record and its steps hold, none that is not written in JSON, which escapes it, can hold U+0000; a run's id can, since any text is one: a start of such a run is refused so, and each other call, which names a run that is kept already, answers what it answers for a run that is not kept, and does not ask the database. A call may also be asked of an attempt's key, a timer's key, a kind or a run to leave out that holds U+0000, which no row can: each is bound in a list that leaves it out, so it is one that the store does not keep, and what the call asks beside it is answered all the same.
//!
//! A key of no text is not refused: `key_sha256` admits the SHA-256 of the empty text as it admits any other, and no call writes it, since a start's key is a text of at least one character ([`StartKey`], starts §3). The runner's word is not checked: a word that this build does not know is another runner's, a runner that a later build serves, so the table keeps it. A `started`, an occurrence, a progress and a timer only for a run that has not ended, and an attempt's text exactly while its run has not ended, are made by the crate's writes alone: every way a run ends passes through the store's one end of a run, which clears them in the transaction that ends it. A record's number not below its parts' `changed` is kept by `RecordWrite::of`, which makes a write of a record with the `changed` that the record gives each part: the adapter keeps a write as it is given.
//!
//! **The calls.** Each call is one transaction on a connection of the pool, held for no longer; its values are bound as the driver's own types, and nothing is set for a session. A call of a transaction is one round trip, whatever it sends:
//!
//! | The call | Round trips |
//! |---|---|
//! | [`KeptRuns::named`], [`KeptRuns::parts`], [`KeptStarts::written`], [`KeptStarts::pending`] | 1 |
//! | [`KeptLiveRuns::live`], [`KeptLiveRuns::occurrences`], [`KeptLiveRuns::timers`], [`KeptLiveRuns::ready_attempts`], [`KeptLiveRuns::attempt`], [`KeptLiveRuns::limits`] | 1 |
//! | [`KeptRuns::start`] with no key | 1: the run, its `started`, its parts and the commit |
//! | [`KeptRuns::start`] with a key | 2: the key and the run that it names, then the rest with its commit, or the rollback of one whose key names a run |
//! | [`KeptRuns::write`] | 2: the run's row, locked and read, then the parts, the number and, where the write ends the run, its end, with the commit, or the rollback of one that writes nothing |
//! | [`KeptLiveRuns::step`] | 2: the run's row, locked and read, and its progress, then each attempt and each timer that the step opens, each settlement that it records for want of a runner, the progress, and what a write of the record writes, with the commit, or the rollback of one that is refused |
//! | [`KeptLiveRuns::hand_out`] | 2: the run's row, locked and read, and the attempt's marks, then what a write of the record writes, and the attempt's hand-out with its first limit, with the commit, or the rollback |
//! | [`KeptLiveRuns::record_settled`] | 2: the run's row, locked and read, the attempt's marks and the run's progress, then the occurrence, the progress and the attempt's end, with the commit, or the rollback |
//! | [`KeptLiveRuns::record_fired`] | 2: the run's row, locked and read, the timer and the run's progress, then the timer's removal, the occurrence and the progress, with the commit, or the rollback |
//! | [`KeptLiveRuns::record_message`] | 2: the run's row, locked and read, and the run's progress, then the occurrence and the progress, with the commit, or the rollback |
//! | [`KeptLiveRuns::beat`] | 2: the attempt's row, locked and read, then its first limit, with the commit, or the rollback |
//! | [`Tables::runner_written`] | 1: the runner's row where none is, the row, and the commit |
//! | [`runner_read`] | 2: which of its two tables are there, then what they hold |
//!
//! beside those of making the connection, where the pool makes one, and one more, the ask, before a call of the ports that finds a doubt standing, as "The gate" says below. The wrapper's limit of a call bounds each round trip, and the first on a connection, the ask where there is one, has the take of the connection counted in it. So a call is answered within as many limits as the table has round trips for it, and one more while a doubt stands: two for a read of the ports, and three for a live write. A pool is taken from one runtime, so the calls run on the runtime that first took a connection of it. A call waits for the locks of another's transaction no longer than the wrapper's limit of a call, and is then answered `Unavailable`.
//!
//! *A read* is one read of the wrapper ([`Connection::read`]), so it reads one state of the rows throughout, and one of the ports' is sent whole with its end and is ended before a row of it is judged. What that does not hold, of a table or a column that another changes whole meanwhile, the wrapper's doc says, and the moves keep to what it asks of them. [`runner_read`] looks for its tables in `pg_class`, as its one state holds it, since a function that looks a name up finds a table made after that state was taken, whose rows the read would not see.
//!
//! *A start* finds the run that its key names and keeps in one transaction. The insert of the key's row, `ON CONFLICT (space, workflow, key_sha256) DO NOTHING`, holds that of starts at once with one key one is kept: it waits where another has written the row and not ended, and writes none where that one was committed, and the read after it finds the run that that one kept. The one transaction holds that nothing stays of a start that is not kept. A start whose run's id is kept already in the space is refused by `runs_records`' key, and is unavailable, unless its key names a run, with which it is then answered.
//!
//! *A write* locks the run's row of `runs_records`, by `SELECT … FOR UPDATE`, before it judges, and a write of the same run waits for it there; so of two at once the second reads the number and the ended mark that the first left, and the two end as they would one after the other. A part is kept where its `changed` is greater than the one held, by the statement that keeps it. That statement takes each part once, as a record holds it: a write that named one part twice the database would refuse (`21000`), and it would be unavailable.
//!
//! *A step, a hand-out, a settlement, a firing and a message* lock the run's row before they judge, as a write does, and read the run's own rows after it: how far the run came, an attempt's marks, a timer. Every write of those rows but a beat waits for that lock, so they stay as the call read them until it ends, and of two such calls of one run at once the second is judged by what the first left. *A beat* locks its attempt's row alone, which a hand-out, a settlement and a run's end write too, and reads no row of its run: an attempt with no text is one of a run that ended. Each of the six takes the lock of the live writes in the same call.
//!
//! No two calls can be ended as a deadlock on each other: a start takes the row of its key before that of its own run; each other write but a beat takes the row of its run before any other, each of that run; a beat takes one row and waits for no other; and no call takes the lock of the live writes alone, so none waits for another there. A start, or a write numbered greater than the record's of a run that has not ended, whose number or a part's `changed` is past 2⁶³ − 1, is unavailable, with nothing kept; an `after` past it holds no part.
//!
//! **What is answered where a call is not served.** Each [`Fault`] of the wrapper is one of the ports' two words, `Unreadable` where the database answered that what the store holds is not as it was kept, and `Unavailable` for any other cause:
//!
//! | The fault | Its cause, for the adapter | The word |
//! |---|---|---|
//! | `Failed`, a code of class `42`, or `3F000` | a table, a column, a key or the schema is gone or is not as the moves made it: the adapter's statements are fixed | `Unreadable` |
//! | `Failed`, `XX001` or `XX002` | a page of a table or of an index is damaged | `Unreadable` |
//! | `Failed`, any other code | a statement cancelled, no room, a row of a write that a table refuses, a text that the database does not take | `Unavailable` |
//! | `Failed`, no code | what the driver met on this side, such as a message that it cannot send | `Unavailable` |
//! | `Unreachable` | no answer, or a connection lost | `Unavailable` |
//! | `CannotServe` | a server starting, stopping or full | `Unavailable` |
//! | `Unverified`, `Refused`, `PasswordUnread` | a connection that cannot be made, or a privilege that is lacked | `Unavailable` |
//! | `Waited` | the limit of a call passed, a take's or a transaction's | `Unavailable` |
//! | `Locked` | the database ended a deadlock: a call holds each table that it has named until it ends, and waits where another changes a whole table, as a move does, so the two can wait on each other. Nothing is wrong with what is kept, and the call asked again is served once the change is made | `Unavailable` |
//! | `RootsUnread`, `Unmade`, `NotAStore`, `Newer`, `Unmoved` | none: a pool's making and the moves alone give them, and the adapter makes neither | `Unavailable` |
//!
//! A row that came and does not hold what was kept is `Unreadable` too, and nothing that the call read is given: a value that is null or of another type than its column's, where another has changed the column; a number or a `changed` below 1, held by the read and never by a cast; a digest not of its form; a `started` that is not an occurrence as the format writes one, nests past the deepest nesting or is followed by more; a start's first occurrence that is no `started`, or none of a live run; a start with no record of its run, or with one numbered below 1, which the starts of pending runs read too; an occurrence or an attempt that is not as the format writes one; a progress that took more than it gave, or gave fewer than 1; a first limit that is none of the three; a space that is not written as a space is; or an instant that is not one. The starts of pending runs are read from the table of the starts, so a live run numbered 1 whose `started` is gone is not among them, and what its start was kept with is unreadable. What another tool writes is outside what the ports promise. [`Tables::runner_written`] and [`runner_read`] answer what the database meets as the wrapper's [`Fault`], which a host refuses as a store's opening is refused.
//!
//! **The gate.** The local runner goes on from what it reads after a write that was answered as unavailable, so while such a write may still be made, no call of the three ports is served ([`KeptLiveRuns`]). Each live write, a call of [`KeptLiveRuns`] that writes, takes a lock of the store's, shared and for its transaction, in the call before the one that commits. No call takes that lock alone, so none waits for another there: it is held to be seen. A commit that is not settled, since no answer says so within the limit or its caller dropped it, leaves a doubt; and the adapter is made with one, since a write of the server before may be in flight. While a doubt stands, each call first asks of `pg_locks` whether the lock is held, in a transaction of its own, so that the call's own reads what stands after. Where it is held, or the ask is not answered, whatever kept it from being so, the call is `Unavailable` and keeps nothing; where it is not held, every write that left a doubt is over, and the doubts that stood as it asked are gone. So of a live write that was answered as unavailable, every later call that is served sees what it wrote, or none does. While no doubt stands, a live write holds no call up at the gate. A start and a [`KeptRuns::write`] take no such lock and leave no doubt, since their port promises no more of them than that each is kept whole or not at all.
//!
//! Four things pass no gate: the moves, which a host makes before it makes an adapter; [`runner_read`], which reads beside the runner's row only whether a run is kept, and no live write makes one; [`Tables::runner_written`], whose one row no live write touches; and the adapters of other contexts over the same pool, which touch no table of runs.
//!
//! What the gate does not cover: a host that vanishes with a call half sent leaves its session holding the lock until the database's keepalives end it, and a commit that waits on the database's disk, or on a standby, holds it until it is done, so every call is unavailable until then; a server that lost its sole use of the store and writes on is not stopped, since the gate says what is in flight as a call asks, and nothing of a write that begins after; a second [`Tables`] over the store does not know a doubt that a write of the first leaves, so a server makes one for a store and shares it; and while a doubt stands each call reads `pg_locks` once, with no bound on how often, though a view that is read very often can slow the database.
//!
//! **A call whose outcome is not known.** Where the `COMMIT` of a call that writes was sent and the connection is lost before its answer came, that answer cannot be read, or the limit of a call passes first, the database may have kept what the call wrote, or may keep it after this answer, and the call answers `Unavailable`, as does one that kept nothing. It is kept whole or not at all. The same start or the same write again waits for one that is being committed; and where that one was kept, the start is answered [`Keep::Named`] with its run where it has a key, and [`NotKept::Unavailable`] where it has none, since its run is kept already, and the write is answered as made. A live write again is served only once the first is over, as the gate has it; and where the first was kept, a beat is answered as made; a message is recorded again, under a number of its own, and the machine counts the two once, by their id; and each other is refused by what the first left, as one that comes second is. Every other refusal says that nothing of the call is kept.
//!
//! **The modules.** `store` holds every statement of the tables of the records, the keys, the starts' `started` and the parts; `live` every statement of the tables of the occurrences, the progress, the attempts and the timers; and `runner` every statement of the table of the store's runner. `gate` holds the pool, by which each call of the ports takes its connection, and the statements of the lock, which name no table. `live` asks of the store's tables by the statements that the store gives, which it sends in its own transaction of a call; and the store makes one call into `live`, its clearing of a run, from its one end of a run.

mod asked;
mod calls;
mod gate;
mod live;
mod moves;
mod runner;
mod store;
mod unserved;

use std::num::NonZeroU64;
use std::sync::Arc;

use access::Space;
use graphs::WorkflowName;
#[cfg(doc)]
use kept_live_runs::KeptLiveRuns;
use kept_runs::{Keep, KeptParts, KeptRuns, KeptStart, NotKept, NotRead};
use kept_starts::{KeptStarts, Pending, Written};
use postgres::{Connection, Fault, Pool, Schema};
use runs::record::RecordWrite;
use runs::{RunId, ServerRunner, StartKey, Whose};

use crate::gate::Gate;
use crate::moves::Names;

pub use crate::moves::{make_runner_table, make_tables};

/// runs' tables in one schema of a Postgres database, through a pool of its connections: the adapter of [`KeptRuns`], of [`KeptLiveRuns`] and of [`KeptStarts`], and the writing of the store's runner.
pub struct Tables {
    /// The gate, by which each call of the ports takes a connection of the pool for as long as its transaction lasts, and takes none while it is not known whether a live write was kept.
    gate: Gate,
    /// The tables' names in the pool's schema.
    names: Names,
}

impl Tables {
    /// Returns the adapter over `pool`, whose schema [`make_tables`] and [`make_runner_table`] have moved, and which other contexts' adapters may take connections of too. It takes no connection itself, so it needs no runtime. A server makes one for a store and shares it, since a doubt is known to that one alone. Its first call asks whether a live write of another server's is in flight, as the crate's head says under "The gate".
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use kinegraph_runs_postgres::{Tables, make_runner_table, make_tables};
    /// use postgres::{Database, Fault, Pool, forward};
    ///
    /// async fn tables(database: &Database) -> Result<Tables, Fault> {
    ///     let schema = &database.schema;
    ///     let moves = [make_tables(schema), make_runner_table(schema)];
    ///     let pool = Arc::new(Pool::new(database)?);
    ///     forward(pool.take().await?, schema, &moves.each_ref().map(String::as_str)).await?;
    ///     Ok(Tables::new(pool))
    /// }
    /// ```
    #[must_use]
    pub fn new(pool: Arc<Pool>) -> Self {
        Self {
            names: Names::in_schema(pool.schema()),
            gate: Gate::new(pool),
        }
    }

    /// Writes `runner` as the store's runner where none is written, and returns whose the store then is, as a server whose runner is `runner` finds it as it takes its store (local §1, temporal §1): [`Whose::This`] where `runner` is the one written, and [`Whose::Other`] where another is, or a word that this build does not know. Of servers that write their runners at once, the first's is written, and each finds it.
    ///
    /// # Errors
    ///
    /// The [`Fault`] that the wrapper gives of what the database met, as a store's opening is refused for it: among them [`Fault::Waited`] where no connection was had, or a call had no answer, within the pool's limit, and [`Fault::Failed`] where the table is not there. Where no answer says what became of the row's commit, the runner may be written all the same, and the same call again finds it.
    pub async fn runner_written(&self, runner: ServerRunner) -> Result<Whose, Fault> {
        runner::runner_written(self.gate.pool(), &self.names, runner).await
    }
}

/// Returns whose the store in `schema` of the database that `connection` reaches is, as a server whose runner is `runner` finds it before it moves the store (local §1, temporal §1), with the connection, clean: [`Whose::This`] where `runner` is written there, [`Whose::Other`] where another runner is, or a word that this build does not know, and, where none is written, [`Whose::This`] for the local runner and [`Whose::Other`] for the other where the store keeps a run, since such a store was the local runner's; and none where it names no runner and keeps no run, which is nobody's yet. It writes nothing, and reads a store at any version: `runs_runner` and `runs_records` are read only where the schema holds them, so a store that runs' moves have not reached, or a schema that is not there, names no runner and keeps no run.
///
/// # Errors
///
/// The [`Fault`] that the wrapper gives of what the database met, as a store's opening is refused for it.
pub async fn runner_read(
    connection: Connection,
    schema: &Schema,
    runner: ServerRunner,
) -> Result<(Connection, Option<Whose>), Fault> {
    runner::runner_read(connection, schema, runner).await
}

impl KeptRuns for Tables {
    async fn named(
        &self,
        space: &Space,
        workflow: &WorkflowName,
        key: &StartKey,
    ) -> Result<Option<RunId>, NotRead> {
        store::named(&self.gate, &self.names, space, workflow, key).await
    }

    async fn start(&self, space: &Space, start: &KeptStart) -> Result<Keep, NotKept> {
        store::start(&self.gate, &self.names, space, start).await
    }

    async fn parts(
        &self,
        space: &Space,
        run: &RunId,
        after: Option<NonZeroU64>,
    ) -> Result<Option<KeptParts>, NotRead> {
        store::parts(&self.gate, &self.names, space, run, after).await
    }

    async fn write(&self, space: &Space, run: &RunId, write: &RecordWrite) -> Result<(), NotKept> {
        store::write(&self.gate, &self.names, space, run, write).await
    }
}

impl KeptStarts for Tables {
    async fn written(&self, space: &Space, run: &RunId) -> Result<Option<Written>, NotRead> {
        store::start_written(&self.gate, &self.names, space, run).await
    }

    async fn pending(&self) -> Result<Vec<Pending>, NotRead> {
        store::pending_starts(&self.gate, &self.names).await
    }
}
