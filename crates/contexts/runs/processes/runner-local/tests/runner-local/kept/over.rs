// SPDX-License-Identifier: Apache-2.0
//! The kind of store that a case is run over: how each of its servers has its store, and the runtime that the case runs on, which is chosen by the kind. A case that holds of either kind is written once, and is handed an [`Over`].

use std::future::Future;

use postgres::Database;

use super::Store;
use crate::on_one_thread;
use crate::place::run;

/// What a case is run over.
pub(crate) enum Over<'d> {
    /// SQLite in memory: each store that the case asks for has empty tables of its own.
    Sqlite,
    /// The schema of a Postgres database, in which runs' tables are made: each store that the case asks for is the one schema, which holds what the stores before it left there.
    Postgres(&'d Database),
}

impl Over<'_> {
    /// Returns the store of a server that starts, as the kind gives it.
    pub(crate) fn store(&self) -> Store {
        match self {
            Self::Sqlite => Store::default(),
            Self::Postgres(database) => Store::in_schema(database),
        }
    }

    /// Runs `test` to its end on a runtime of one thread, on which each runner's task is spawned: over SQLite, on [`on_one_thread`]'s, and over Postgres on one that has the clock and the sockets that a pool's connections need. What is left spawned is dropped with the runtime, a pool's connections among it.
    pub(crate) fn run<T>(&self, test: impl Future<Output = T>) -> T {
        match self {
            Self::Sqlite => on_one_thread(test),
            Self::Postgres(_) => run(test),
        }
    }
}
