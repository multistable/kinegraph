// SPDX-License-Identifier: Apache-2.0
//! A store that a server does not start on, or that `migrate` does not move: the details of the program's own reasons `store_refused` and `store_unreachable` (command line §5), each a case of [`ProgramRefusal`](crate::ProgramRefusal).
//!
//! `store_refused`'s `why` holds every word of §5's table, and the line's schema states each. A word whose keys differ by the kind of the store, as `not_made`'s do, is two cases here that write one word, each with the keys of its kind: a `sqlite` store is named by its file, and a `postgres` one by its schema, or by its database's own code, `sqlstate`. No case holds what a database said beside its code, but for a move that it refused, since only there does the page give it a key.

use schemars::JsonSchema;
use serde::Serialize;

/// The details of `store_refused`: why the store is refused, by the first of its three stages that does not pass, reaching, holding and reading it, with the keys beside it (command line §5).
///
/// It writes the details; it states no schema. The line's schema states `store_refused`'s words by hand, in `store_refused()` of `line/schema.rs`, every word of §5's table among them, each described by its row, so a case here names its row and says no more than whose store it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum StoreRefused {
    /// The row of `memory` (command line §5).
    Memory,
    /// The row of `not_verified` (command line §5).
    NotVerified {
        /// The host, as `store.url` names it.
        host: String,
    },
    /// The row of `not_a_store` (command line §5), of a `sqlite` store.
    NotAStore {
        /// The file, as the system resolves it.
        path: String,
    },
    /// The row of `not_a_store` (command line §5), of a `postgres` store.
    #[serde(rename = "not_a_store")]
    SchemaNotAStore {
        /// The schema, as the settings name it.
        schema: String,
    },
    /// The row of `not_admitted` (command line §5), of a `sqlite` store.
    NotAdmitted {
        /// The file, as the system resolves it.
        path: String,
        /// The setting that the file does not keep, as SQLite names it, where that is why.
        #[serde(skip_serializing_if = "Option::is_none")]
        setting: Option<&'static str>,
    },
    /// The row of `not_admitted` (command line §5), of a `postgres` store.
    #[serde(rename = "not_admitted")]
    DatabaseNotAdmitted {
        /// The database's own code for its refusal.
        sqlstate: String,
    },
    /// The row of `in_use` (command line §5), where no database gave a code.
    InUse,
    /// The row of `in_use` (command line §5), where a `postgres` database answered that a lock is not to be had.
    #[serde(rename = "in_use")]
    DatabaseInUse {
        /// The database's own code for its answer.
        sqlstate: String,
    },
    /// The row of `other_runner` (command line §5).
    OtherRunner,
    /// The row of `not_made` (command line §5), of a `sqlite` store.
    NotMade {
        /// The file, as the system resolves it.
        path: String,
    },
    /// The row of `not_made` (command line §5), of a `postgres` store.
    #[serde(rename = "not_made")]
    SchemaNotMade {
        /// The schema, as the settings name it.
        schema: String,
    },
    /// The row of `version` (command line §5).
    Version {
        /// The version of the store that the build is at.
        server_version: u32,
        /// The store's version, where there is a store.
        #[serde(skip_serializing_if = "Option::is_none")]
        store_version: Option<u32>,
    },
    /// The row of `not_moved` (command line §5).
    NotMoved {
        /// The version of the store that the build is at.
        server_version: u32,
        /// The store's version: the one before the move that was not made.
        store_version: u32,
        /// Why the move was not made, under the key that says it.
        #[serde(flatten)]
        cause: MoveNotMade,
    },
}

/// Why a move of a store was not made: one of the two keys beside `not_moved`'s versions (command line §5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum MoveNotMade {
    /// The database refused the move, from its first statement to its commit, for what a statement says or for what the store holds.
    Refused {
        /// What the database said as it refused, in its words.
        said: String,
    },
    /// Once the move's statements had run, a row of `table` references no row.
    Dangling {
        /// The table of that row, as the database names it.
        table: String,
    },
}

/// The details of `store_unreachable`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct StoreUnreachable {
    /// What the system says, in its words; but where a `postgres` database does not answer within `store.timeout`, or answers that it cannot serve for now, the program's one sentence of that cause, the same each time; and where the file that `store.ca` names is not a file of certificates in PEM, or holds no certificate, a sentence of the program's own that says which, and names the file.
    pub why: String,
    /// The code that a `postgres` database gave, where it gave one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sqlstate: Option<String>,
}
