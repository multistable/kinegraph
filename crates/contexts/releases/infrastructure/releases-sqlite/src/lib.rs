// SPDX-License-Identifier: Apache-2.0
//! releases' tables in a SQLite database, read through `kinegraph-sqlite`, the one crate that names SQLite's library: the two moves that make them, and [`Tables`], the adapter of the port that keeps the deployments of each space and, from the same tables, of access's port that names the spaces in which something was deployed.
//!
//! **The moves.** [`MAKE_TABLES`] makes releases' first four tables, and [`KEEP_DEPLOYMENTS`], the move after it, six more, which keep each deployment whole; each table is `STRICT`, so that a column holds values of its own type alone, and each named `releases_` and then what it holds. A host puts both, in that order, in the one list of moves that it hands `kinegraph-store`, which moves a store by `kinegraph-sqlite`'s `forward`, and hands [`Tables::new`] a connection to a database that the list has moved; the adapter makes no table itself. Like every move, it begins and ends no transaction, since `forward` refuses a move that does; and a later move of releases' that rebuilds a table that another references keeps its rows, since `forward` runs a move with foreign keys off, and is refused as `Dangling` where a row then references no row.
//!
//! - `releases_deployments` holds each deployment kept, by its space and its number, from 1 to 2³² − 1: a space's last number is the greatest that it holds.
//! - `releases_revisions` holds each revision kept, by its space, its workflow and its digest, with its document's text; its digest is written as deployments §1 writes one.
//! - `releases_manifests` holds each manifest's text of a revision, by the revision's key and its place among them, from 0.
//! - `releases_live` holds the live revision of each workflow of a space, by its space and its workflow, with its digest, which names a revision kept. A workflow retired has no row.
//! - `releases_made` holds, of each deployment kept, by its space and its number, who made it, when, as an instant is written (types §2.6), and whether it pruned, 1 or 0.
//! - `releases_labels` holds each label of a deployment, by the deployment's key and the label's name, with its text.
//! - `releases_evidence` holds a deployment's evidence, by its key, as the JSON text of the object that it was given; a deployment given none has no row.
//! - `releases_changes` holds each change of a deployment, by its key and the change's workflow, with its word, `added`, `retired` or `changed`.
//! - `releases_changed_to` holds the revision live after each change of `added` or `changed`, by the change's key, with its digest, which names a revision kept.
//! - `releases_differs` holds each name of what differs in a change of `changed`, by the change's key, its list, `nodes`, `fields` or `kinds`, and its place in the list, from 0.
//!
//! A deployment kept before [`KEEP_DEPLOYMENTS`] has no row in `releases_made`, so `deployment` gives none for its number: a release before the first promises nothing of what an earlier build kept (versions, its opening).
//!
//! **What the tables hold.** Their types, `CHECK`s and keys refuse a value of another type than its column's, a deployment's number outside 1 to 2³² − 1, a digest not of deployments §1's form, a manifest's place below 0, a manifest or a live revision of no revision kept, a record, a label, evidence or a change of no deployment kept, a `prune` other than 0 and 1, a change's word other than its three, a revision changed to of no change or of no revision kept, a name of what differs of no change, of a list other than its three or at a place below 0, a NULL in any column, and a second row of one key, and nothing more. Names of their form, and a revision's places that run from 0 with no gap, are made by the adapter's writes and checked by its reads; a space's numbers with no gap, and a deployment in the space of each live revision, are made by its writes alone.
//!
//! **The calls.** Each call is one transaction on the one connection, which the calls take in turn: [`KeptDeployments::keep`] one that takes the write lock at its start, so that comparing its `after` with the space's last number and keeping it are one step, and each other one that reads one state of the database throughout. The work is done before the future is returned, so each future is ready at once; that work blocks the thread that calls, for as long as SQLite runs, waits its busy time, or another call holds the connection, and on which thread it runs is the host's to decide. A revision is written only where it is not kept yet, so a revision kept already keeps the texts that it was first kept with. Names are ordered as SQLite's `BINARY` collation compares texts: byte by byte.
//!
//! A call answers [`NotRead::Unreadable`], or [`NotKept::Unreadable`] where a keep reads it, where what the database holds cannot be read back as it was kept, and nothing that the call read is given: a row, such as a text that is not UTF-8, a value of another type than its column's, a space's name, a workflow's name or a digest not of its form, a number past 2³² − 1, a live revision of no revision kept, which `live` cannot give, a revision's manifests whose places do not run from 0 with no gap, or, of a deployment read back, an instant, a label, evidence or a kind not of its form, a `prune` other than 0 and 1, a change's word other than its three, a change of `added` or `changed` with no revision or one of `retired` with one, or the names of what differs whose places do not run from 0 with no gap; a table or a column that is gone, from the first call that meets it and each after; or a damaged page or a file that is no database. `workflows` lists a live revision of no revision kept as it stands, since it reads the name and the digest alone, beside each workflow that has a revision kept and no live one, with none, and `live_of` gives its digest so too, since it reads the digest alone; the tables' foreign key refuses such a row, and a call answers [`NotRead::Unreadable`] only for what it reads itself. Where SQLite fails it otherwise, as where another connection holds the database past the connection's busy time, it answers [`NotRead::Unavailable`], or [`NotKept::Unavailable`], and nothing of it is kept; a keep over a space whose last number is 2³² − 1, after which there is none, is unavailable too. access's port is answered the same of the spaces: unreadable, or unavailable. The adapter never panics on a row, and writes none that it cannot read: a workflow's name and a space's name are each held by its type, and it places its manifests from 0. What another tool writes is outside what the port promises.

mod keeping;
mod reading;

use std::collections::BTreeSet;
use std::future::{Future, ready};
use std::num::{NonZeroU8, NonZeroU32};
use std::sync::{Mutex, MutexGuard};

use access::Space;
use deployed_spaces::DeployedSpaces;
use deployments::Kept;
use graphs::{Digest, WorkflowName};
use kept_deployments::{Deployment, KeptDeployments, LiveKept, NotKept, NotRead};
use releases::Workflow;
use sqlite::Connection;

/// releases' first move: the text of the statements that make its first four tables, as the crate's head describes them.
pub const MAKE_TABLES: &str = "
CREATE TABLE releases_deployments (
    space TEXT NOT NULL,
    number INTEGER NOT NULL CHECK (number BETWEEN 1 AND 4294967295),
    PRIMARY KEY (space, number)
) STRICT;

CREATE TABLE releases_revisions (
    space TEXT NOT NULL,
    workflow TEXT NOT NULL,
    digest TEXT NOT NULL CHECK (
        length(digest) = 71
        AND length(CAST(digest AS BLOB)) = 71
        AND substr(digest, 1, 7) = 'sha256:'
        AND substr(digest, 8) NOT GLOB '*[^0-9a-f]*'
    ),
    document TEXT NOT NULL,
    PRIMARY KEY (space, workflow, digest)
) STRICT;

CREATE TABLE releases_manifests (
    space TEXT NOT NULL,
    workflow TEXT NOT NULL,
    digest TEXT NOT NULL,
    place INTEGER NOT NULL CHECK (place >= 0),
    manifest TEXT NOT NULL,
    PRIMARY KEY (space, workflow, digest, place),
    FOREIGN KEY (space, workflow, digest) REFERENCES releases_revisions (space, workflow, digest)
) STRICT;

CREATE TABLE releases_live (
    space TEXT NOT NULL,
    workflow TEXT NOT NULL,
    digest TEXT NOT NULL,
    PRIMARY KEY (space, workflow),
    FOREIGN KEY (space, workflow, digest) REFERENCES releases_revisions (space, workflow, digest)
) STRICT;
";

/// releases' second move: the text of the statements that make the six tables that keep each deployment whole, as the crate's head describes them. It comes after [`MAKE_TABLES`] in a host's list of moves.
pub const KEEP_DEPLOYMENTS: &str = "
CREATE TABLE releases_made (
    space TEXT NOT NULL,
    number INTEGER NOT NULL,
    made_by TEXT NOT NULL,
    made_at TEXT NOT NULL,
    prune INTEGER NOT NULL CHECK (prune IN (0, 1)),
    PRIMARY KEY (space, number),
    FOREIGN KEY (space, number) REFERENCES releases_deployments (space, number)
) STRICT;

CREATE TABLE releases_labels (
    space TEXT NOT NULL,
    number INTEGER NOT NULL,
    name TEXT NOT NULL,
    text TEXT NOT NULL,
    PRIMARY KEY (space, number, name),
    FOREIGN KEY (space, number) REFERENCES releases_made (space, number)
) STRICT;

CREATE TABLE releases_evidence (
    space TEXT NOT NULL,
    number INTEGER NOT NULL,
    evidence TEXT NOT NULL,
    PRIMARY KEY (space, number),
    FOREIGN KEY (space, number) REFERENCES releases_made (space, number)
) STRICT;

CREATE TABLE releases_changes (
    space TEXT NOT NULL,
    number INTEGER NOT NULL,
    workflow TEXT NOT NULL,
    change TEXT NOT NULL CHECK (change IN ('added', 'retired', 'changed')),
    PRIMARY KEY (space, number, workflow),
    FOREIGN KEY (space, number) REFERENCES releases_made (space, number)
) STRICT;

CREATE TABLE releases_changed_to (
    space TEXT NOT NULL,
    number INTEGER NOT NULL,
    workflow TEXT NOT NULL,
    digest TEXT NOT NULL,
    PRIMARY KEY (space, number, workflow),
    FOREIGN KEY (space, number, workflow) REFERENCES releases_changes (space, number, workflow),
    FOREIGN KEY (space, workflow, digest) REFERENCES releases_revisions (space, workflow, digest)
) STRICT;

CREATE TABLE releases_differs (
    space TEXT NOT NULL,
    number INTEGER NOT NULL,
    workflow TEXT NOT NULL,
    list TEXT NOT NULL CHECK (list IN ('nodes', 'fields', 'kinds')),
    place INTEGER NOT NULL CHECK (place >= 0),
    name TEXT NOT NULL,
    PRIMARY KEY (space, number, workflow, list, place),
    FOREIGN KEY (space, number, workflow) REFERENCES releases_changes (space, number, workflow)
) STRICT;
";

/// releases' tables in one SQLite database, through one connection that the calls take in turn: the adapter of [`KeptDeployments`] and of [`DeployedSpaces`].
#[derive(Debug)]
pub struct Tables {
    /// The connection to the database, which one call holds at a time.
    connection: Mutex<Connection>,
}

impl Tables {
    /// Returns the adapter over `connection`, to a database that [`MAKE_TABLES`] and [`KEEP_DEPLOYMENTS`] have moved.
    ///
    /// `connection` is one that `sqlite::make` or `sqlite::open` gave, to a file in the write-ahead log, with its busy time and `foreign_keys = ON`; or one that `sqlite::memory` gave, to a database in memory, with `foreign_keys = ON` alone; or one that `sqlite::SharedMemory` opened, to a database in memory that the connections of one process share by its name, with its busy time and `foreign_keys = ON`, over which no two transactions overlap where every call runs on one thread, as the server's runtime does (`Listening` in `crates/hosts/kinegraph/src/serve.rs`). The calls are written for such a one: on a file in the rollback journal, a keep would stop the reads of other connections, and with foreign keys off, the tables would take a manifest or a live revision of no revision kept.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_releases_sqlite::{KEEP_DEPLOYMENTS, MAKE_TABLES, Tables};
    /// use sqlite::{forward, memory};
    ///
    /// let mut connection = memory()?;
    /// forward(&mut connection, &[MAKE_TABLES, KEEP_DEPLOYMENTS])?;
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

impl KeptDeployments for Tables {
    fn live(&self, space: &Space) -> impl Future<Output = Result<LiveKept, NotRead>> + Send {
        ready(
            self.connection()
                .and_then(|mut connection| reading::live(&mut connection, space)),
        )
    }

    fn revisions(
        &self,
        space: &Space,
        asked: &BTreeSet<(WorkflowName, Digest)>,
    ) -> impl Future<Output = Result<Vec<Kept>, NotRead>> + Send {
        ready(
            self.connection()
                .and_then(|mut connection| reading::revisions(&mut connection, space, asked)),
        )
    }

    fn workflows(
        &self,
        space: &Space,
        after: Option<&WorkflowName>,
        limit: NonZeroU8,
    ) -> impl Future<Output = Result<Vec<Workflow>, NotRead>> + Send {
        ready(
            self.connection()
                .and_then(|connection| reading::workflows(&connection, space, after, limit)),
        )
    }

    fn live_of(
        &self,
        space: &Space,
        workflow: &WorkflowName,
    ) -> impl Future<Output = Result<Option<Digest>, NotRead>> + Send {
        ready(
            self.connection()
                .and_then(|connection| reading::live_of(&connection, space, workflow)),
        )
    }

    fn keep(
        &self,
        space: &Space,
        deployment: &Deployment,
    ) -> impl Future<Output = Result<NonZeroU32, NotKept>> + Send {
        ready(match self.connection() {
            Ok(mut connection) => keeping::keep(&mut connection, space, deployment),
            Err(not_read) => Err(not_read.into()),
        })
    }

    fn deployment(
        &self,
        space: &Space,
        number: NonZeroU32,
    ) -> impl Future<Output = Result<Option<releases::Deployment>, NotRead>> + Send {
        ready(
            self.connection()
                .and_then(|mut connection| reading::deployment(&mut connection, space, number)),
        )
    }
}

impl DeployedSpaces for Tables {
    fn spaces(
        &self,
    ) -> impl Future<Output = Result<BTreeSet<Space>, deployed_spaces::NotRead>> + Send {
        ready(
            (self.connection())
                .and_then(|connection| reading::spaces(&connection))
                .map_err(|not_read| match not_read {
                    NotRead::Unavailable => deployed_spaces::NotRead::Unavailable,
                    NotRead::Unreadable => deployed_spaces::NotRead::Unreadable,
                }),
        )
    }
}
