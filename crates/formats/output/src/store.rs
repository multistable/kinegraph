// SPDX-License-Identifier: Apache-2.0
//! A store that a server does not start on, or that `migrate` does not move: the details of the program's own reasons `store_refused` and `store_unreachable` (command line §5), each a case of [`ProgramRefusal`](crate::ProgramRefusal).
//!
//! `store_refused`'s `why` holds the cases that this build writes. `not_verified`, which only a `postgres` store gives, and `other_runner`, which only the holding of a store gives, are added by what first writes them; so is `sqlstate`, which only a `postgres` database gives, among the details of `in_use`, `not_admitted` and `store_unreachable`, and `schema`, among those of `not_made`.

use own_members::own_members_only;
use schemars::JsonSchema;
use serde::Serialize;

/// The details of `store_refused`: why the store is refused, by the first of its three stages that does not pass, reaching, holding and reading it, with the keys beside it (command line §5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "why", rename_all = "snake_case")]
#[schemars(transform = own_members_only)]
pub enum StoreRefused {
    /// Reaching it: `migrate` is asked to move a `memory` store, which it refuses (versions §3).
    Memory,
    /// At any stage: the file that `store.data` names is there, and is not a SQLite database or is found damaged.
    NotAStore {
        /// The file, as the system resolves it.
        path: String,
    },
    /// At any stage: the store answers and refuses the server for a cause that no other case and no reason for now names: the system refuses it the writing of a `sqlite` store's file that is there.
    NotAdmitted {
        /// The file, as the system resolves it.
        path: String,
    },
    /// Holding it, or at any stage: another server, or another program, holds the store: it does not give a server whose runner is local sole use (local runner §1), or, at any stage, it holds the store locked against whoever meets it: a `sqlite` store's file.
    InUse,
    /// Reading it: the store is missing, and the system refuses to make it: the file of a `sqlite` store.
    NotMade {
        /// The file, as the system resolves it.
        path: String,
    },
    /// Reading it: the store is at a version that the build does not serve, or a server in production finds none (versions §3).
    Version {
        /// The version of the store that the build is at.
        server_version: u32,
        /// The store's version, where there is a store.
        #[serde(skip_serializing_if = "Option::is_none")]
        store_version: Option<u32>,
    },
}

/// The details of `store_unreachable`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct StoreUnreachable {
    /// What the system says, in its words.
    pub why: String,
}
