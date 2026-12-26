// SPDX-License-Identifier: Apache-2.0
//! A store that a server does not start on, or that `migrate` does not move: the details of the program's own reasons `store_refused` and `store_unreachable` (command line §5), each a case of [`ProgramRefusal`](crate::ProgramRefusal).
//!
//! `store_refused`'s `why` holds the cases that this build writes, and the line's schema states every word of §5's table. `not_verified`, which only a `postgres` store gives, is added by what first writes it; so is `sqlstate`, which only a `postgres` database gives, among the details of `in_use`, `not_admitted` and `store_unreachable`, and `schema`, among those of `not_made`.

use schemars::JsonSchema;
use serde::Serialize;

/// The details of `store_refused`: why the store is refused, by the first of its three stages that does not pass, reaching, holding and reading it, with the keys beside it (command line §5).
///
/// It writes the details; it states no schema. The line's schema states `store_refused`'s words by hand, in `store_refused()` of `line/schema.rs`, every word of §5's table among them, whether or not this build writes it, each described by its row, so a case here names its row and says no more.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum StoreRefused {
    /// The row of `memory` (command line §5).
    Memory,
    /// The row of `not_a_store` (command line §5).
    NotAStore {
        /// The file, as the system resolves it.
        path: String,
    },
    /// The row of `not_admitted` (command line §5).
    NotAdmitted {
        /// The file, as the system resolves it.
        path: String,
        /// The setting that the file does not keep, as SQLite names it, where that is why.
        #[serde(skip_serializing_if = "Option::is_none")]
        setting: Option<&'static str>,
    },
    /// The row of `in_use` (command line §5).
    InUse,
    /// The row of `other_runner` (command line §5).
    OtherRunner,
    /// The row of `not_made` (command line §5).
    NotMade {
        /// The file, as the system resolves it.
        path: String,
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
    /// What the system says, in its words.
    pub why: String,
}
