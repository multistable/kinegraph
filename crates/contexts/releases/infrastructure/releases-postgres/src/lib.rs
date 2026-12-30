// SPDX-License-Identifier: Apache-2.0
//! releases' tables in one schema of a Postgres database, read through `kinegraph-postgres`, the one crate that names Postgres's library: the moves that make them, and [`Tables`], the adapter of the port that keeps the deployments of each space and, from the same tables, of access's port that names the spaces in which something was deployed.
//!
//! **The moves.** [`make_tables`] makes releases' first four tables, and [`keep_deployments`], the move after it, six more, which keep each deployment whole; each table is named `releases_` and then what it holds. A move names each table with its schema, so each is made for one: a host gives both the store's [`Schema`](postgres::Schema), puts the two texts, in that order, in the one list of moves that it hands [`forward`](postgres::forward), and hands [`Tables::new`] a pool of a database whose schema the list has moved; the adapter makes no table itself. They are the two moves that `kinegraph-releases-sqlite` gives under the same names, one for one, so that a list that holds one kind's in the places of the other's has the same count, and a store's version says the same of either kind (versions §3). Neither begins or ends a transaction, since `forward` does.
//!
//! - `releases_deployments` holds each deployment kept, by its space and its number, from 1 to 2³² − 1: a space's last number is the greatest that it holds.
//! - `releases_revisions` holds each revision kept, by its space, its workflow and its digest, with its document's text; its digest is written as deployments §1 writes one.
//! - `releases_manifests` holds each manifest's text of a revision, by the revision's key and its place among them, from 0.
//! - `releases_live` holds the live revision of each workflow of a space, by its space and its workflow, with its digest, which names a revision kept. A workflow retired has no row.
//! - `releases_made` holds, of each deployment kept, by its space and its number, who made it, when, as an instant is written (types §2.6), and whether it pruned.
//! - `releases_labels` holds each label of a deployment, by the deployment's key and the label's name, with its text.
//! - `releases_evidence` holds a deployment's evidence, by its key, as the JSON text of the object that it was given; a deployment given none has no row.
//! - `releases_changes` holds each change of a deployment, by its key and the change's workflow, with its word, `added`, `retired` or `changed`.
//! - `releases_changed_to` holds the revision live after each change of `added` or `changed`, by the change's key, with its digest, which names a revision kept.
//! - `releases_differs` holds each name of what differs in a change of `changed`, by the change's key, its list, `nodes`, `fields` or `kinds`, and its place in the list, from 0.
//!
//! A deployment that has its number and no row in `releases_made`, as [`make_tables`] alone lets one be kept, is read by `deployment` as none, and its number stays taken: a release before the first promises nothing of what an earlier build kept (versions, its opening).
//!
//! **The database's encoding is UTF-8.** The crate is written for such a database, and promises nothing of a text that a database of another encoding cannot give or take as UTF-8.
//!
//! **What the tables hold.** A column is `text`, `bigint` or `boolean`, none is null, and each text by which a row is found or a read is ordered has the collation `C`, which compares bytes, whatever collation the database was made with: the port orders names so, and a key's own index then serves the order. The tables' checks, keys and foreign keys refuse a deployment's number outside 1 to 2³² − 1, a digest not of deployments §1's form, a manifest's place below 0, a manifest or a live revision of no revision kept, a record, a label, evidence or a change of no deployment kept, a change's word other than its three, a revision changed to of no change or of no revision kept, a name of what differs of no change, of a list other than its three or at a place below 0, a null in any column, and a second row of one key; and, of what those admit, nothing but a row that takes more than the 2,704 bytes that a row of an index holds at most, counted once Postgres has compressed its texts, which no keep writes: each text of a key is the name of a space, of a workflow or of a label, 63 characters at most, a digest, or one of the three words that name a list of what differs. Four things their types leave no way to write: a value of another type than its column's, a `prune` other than true and false, a text that is not UTF-8, and a text that holds U+0000. A deployment can hold the last, as the name of a node that differs may where its constructor, which judges nothing, made it: the database refuses it (`22021`), so a keep of it keeps nothing and is unavailable. Names of their form, and a revision's places that run from 0 with no gap, are made by the adapter's writes and checked by its reads; a space's numbers with no gap, and a deployment in the space of each live revision, are made by its writes alone.
//!
//! **The calls.** Each call is one transaction on a connection of the pool, held for no longer; its values are bound as the driver's own types, and nothing is set for a session. A call of a transaction is one round trip, whatever it sends:
//!
//! | The call | Round trips |
//! |---|---|
//! | `live`, `revisions`, `workflows`, `live_of`, `deployment`, `spaces` | 1 |
//! | `keep` | 2: the compare and the number, then the rest with its commit, or the rollback of one that is not kept |
//!
//! beside those of making the connection, where the pool makes one. A pool is taken from one runtime, so the calls run on the runtime that first took a connection of it. A call waits for the locks of another's transaction no longer than the wrapper's limit of a call, and is then answered `Unavailable`.
//!
//! *A read* is one read of the wrapper ([`Connection::read`](postgres::Connection::read)), sent whole with its end, so it reads one state of the rows throughout, and it is ended before a row of it is judged. What that does not hold, of a table or a column that another changes whole meanwhile, the wrapper's doc says, and the moves keep to what it asks of them.
//!
//! *A keep* is one step, and each sentence of the port's is held by one thing. The first call reads the space's last number, which is compared with the deployment's `after`, and writes the next number's row, `ON CONFLICT (space, number) DO NOTHING`: that insert on the key holds that of keeps over one `after` one is kept, since it waits where another has written the row and not ended, and writes none where that one was committed. The compare holds that no number is passed over. The one transaction holds that nothing stays of a keep that is not kept. [`NotKept::Moved`] is answered for the compare and for the row that was not written, and for nothing else; what the database refuses is the fault that it is. A revision is written only where it is not kept already, with its manifests, so one kept already keeps the texts that it was first kept with.
//!
//! **What is answered where a call is not served.** Each [`Fault`](postgres::Fault) of the wrapper is one of the port's two words, `Unreadable` where the database answered that what the store holds is not as it was kept, and `Unavailable` for any other cause:
//!
//! | The fault | Its cause, for the adapter | The word |
//! |---|---|---|
//! | `Failed`, a code of class `42`, or `3F000` | a table, a column, a key or the schema is gone or is not as the moves made it: the adapter's statements are fixed | `Unreadable` |
//! | `Failed`, `XX001` or `XX002` | a page of a table or of an index is damaged | `Unreadable` |
//! | `Failed`, any other code | a statement cancelled, no room, a row of a keep that a table refuses | `Unavailable` |
//! | `Failed`, no code | what the driver met on this side, such as a message that it cannot send | `Unavailable` |
//! | `Unreachable` | no answer, or a connection lost | `Unavailable` |
//! | `CannotServe` | a server starting, stopping or full | `Unavailable` |
//! | `Unverified`, `Refused`, `PasswordUnread` | a connection that cannot be made, or a privilege that is lacked | `Unavailable` |
//! | `Waited` | the limit of a call passed, a take's or a transaction's | `Unavailable` |
//! | `Locked` | the database ended a deadlock: a call holds each table that it has named until it ends, and waits where another changes a whole table, as a move does, so the two can wait on each other. Nothing is wrong with what is kept, and the call asked again is served once the change is made | `Unavailable` |
//! | `RootsUnread`, `Unmade`, `NotAStore`, `Newer`, `Unmoved` | none: a pool's making and the moves alone give them, and the adapter makes neither | `Unavailable` |
//!
//! A row that came and does not hold what was kept is `Unreadable` too, and nothing that the call read is given: a value that is null or of another type than its column's, where another has changed the column; a space's name, a workflow's name or a digest not of its form; a last number outside 1 to 2³² − 1, held by the read and never by a cast; a live revision of no revision kept, which `live` cannot give; a revision's manifests whose places do not run from 0 with no gap; and, of a deployment read back, an instant, a label, evidence, a node's name or a kind not of its form, a change's word or a list other than its three, a change of `added` or `changed` with no revision or one of `retired` with one, and names of what differs under a change of another word than `changed`, or whose places do not run from 0 with no gap. `workflows` lists a live revision of no revision kept as it stands, and `live_of` gives its digest so too, since they read the name and the digest alone. A keep over a space whose last number is 2³² − 1, after which there is none, is unavailable.
//!
//! **A keep whose outcome is not known.** Where a keep's `COMMIT` was sent and the connection is lost before its answer came, that answer cannot be read, or the limit of a call passes first, the database may have kept the deployment, or may keep it after this answer, and the keep answers [`NotKept::Unavailable`], as does one that kept nothing. A caller may rely on this: it is kept whole or not at all; and the next keep over the same `after`, which waits for one that is being committed, is [`NotKept::Moved`] where it was kept, so none is kept twice over one number. Every other answer that is not a number says that nothing of the deployment is kept.

mod asked;
mod deployment;
mod keeping;
mod moves;
mod reading;
mod unserved;

use std::collections::BTreeSet;
use std::num::{NonZeroU8, NonZeroU32};
use std::sync::Arc;

use access::Space;
use deployed_spaces::DeployedSpaces;
use deployments::Kept;
use graphs::{Digest, WorkflowName};
use kept_deployments::{Deployment, KeptDeployments, LiveKept, NotKept, NotRead};
use postgres::Pool;
use releases::Workflow;

use crate::moves::Names;

pub use crate::moves::{keep_deployments, make_tables};

/// releases' tables in one schema of a Postgres database, through a pool of its connections: the adapter of [`KeptDeployments`] and of [`DeployedSpaces`].
pub struct Tables {
    /// The pool, of which each call takes a connection for as long as its transaction lasts.
    pool: Arc<Pool>,
    /// The tables' names in the pool's schema.
    names: Names,
}

impl Tables {
    /// Returns the adapter over `pool`, whose schema [`make_tables`] and [`keep_deployments`] have moved, and which other contexts' adapters may take connections of too. It takes no connection itself, so it needs no runtime.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use kinegraph_releases_postgres::{Tables, keep_deployments, make_tables};
    /// use postgres::{Database, Fault, Pool, forward};
    ///
    /// async fn tables(database: &Database) -> Result<Tables, Fault> {
    ///     let schema = &database.schema;
    ///     let moves = [make_tables(schema), keep_deployments(schema)];
    ///     let pool = Arc::new(Pool::new(database)?);
    ///     forward(pool.take().await?, schema, &moves.each_ref().map(String::as_str)).await?;
    ///     Ok(Tables::new(pool))
    /// }
    /// ```
    #[must_use]
    pub fn new(pool: Arc<Pool>) -> Self {
        Self {
            names: Names::in_schema(pool.schema()),
            pool,
        }
    }
}

impl KeptDeployments for Tables {
    async fn live(&self, space: &Space) -> Result<LiveKept, NotRead> {
        reading::live(&self.pool, &self.names, space).await
    }

    async fn revisions(
        &self,
        space: &Space,
        asked: &BTreeSet<(WorkflowName, Digest)>,
    ) -> Result<Vec<Kept>, NotRead> {
        reading::revisions(&self.pool, &self.names, space, asked).await
    }

    async fn workflows(
        &self,
        space: &Space,
        after: Option<&WorkflowName>,
        limit: NonZeroU8,
    ) -> Result<Vec<Workflow>, NotRead> {
        reading::workflows(&self.pool, &self.names, space, after, limit).await
    }

    async fn live_of(
        &self,
        space: &Space,
        workflow: &WorkflowName,
    ) -> Result<Option<Digest>, NotRead> {
        reading::live_of(&self.pool, &self.names, space, workflow).await
    }

    async fn keep(&self, space: &Space, deployment: &Deployment) -> Result<NonZeroU32, NotKept> {
        keeping::keep(&self.pool, &self.names, space, deployment).await
    }

    async fn deployment(
        &self,
        space: &Space,
        number: NonZeroU32,
    ) -> Result<Option<releases::Deployment>, NotRead> {
        deployment::deployment(&self.pool, &self.names, space, number).await
    }
}

impl DeployedSpaces for Tables {
    async fn spaces(&self) -> Result<BTreeSet<Space>, deployed_spaces::NotRead> {
        (reading::spaces(&self.pool, &self.names).await).map_err(|not_read| match not_read {
            NotRead::Unavailable => deployed_spaces::NotRead::Unavailable,
            NotRead::Unreadable => deployed_spaces::NotRead::Unreadable,
        })
    }
}
