// SPDX-License-Identifier: Apache-2.0
//! The leaf `migrate`: the server's store, as its settings name it, in a SQLite file or in a Postgres database, moved forward by the program's moves for its kind (versions §3), and the result that its line carries (command line §2).

use std::io;

use output::{Migrated, ProgramRefusal};
use postgres::Schema;
use settings::AnyStore;

/// Every move of a `sqlite` store, in their one order, each the text of its statements: a store's version is how many of them it holds, so the version of the store that this build is at is their count, 4. Each context's tables stand in its adapter, which gives the moves that make them: releases' tables, then runs', then the table of the store's runner, whose move writes `local` into a store that keeps a run; `migrate` makes that table, and reads no runner and writes none of its own; then releases' tables that keep each deployment whole, under which a deployment kept before them has no record of who made it.
///
/// A `postgres` store has the same four in the same order, each with the statements of that kind's own adapter, so that one version says the same tables of either kind: [`moves`] gives them for the store's schema.
pub(crate) const MOVES: &[&str] = &[
    releases_sqlite::MAKE_TABLES,
    runs_sqlite::MAKE_TABLES,
    runs_sqlite::MAKE_RUNNER_TABLE,
    releases_sqlite::KEEP_DEPLOYMENTS,
];

/// Returns every move of a `postgres` store whose tables are in `schema`, in their one order, as [`MOVES`] says.
pub(crate) fn moves(schema: &Schema) -> Vec<String> {
    vec![
        releases_postgres::make_tables(schema),
        runs_postgres::make_tables(schema),
        runs_postgres::make_runner_table(schema),
        releases_postgres::keep_deployments(schema),
    ]
}

/// Why a store is not moved.
pub(crate) enum NotMigrated {
    /// The program's refusal of the store's reason (command line §5).
    Refused(ProgramRefusal),
    /// The system does not give what the connection to a database runs on, and answered so: no reason of the command line names it, and it is said in the log alone.
    Unrun(io::Error),
}

/// Moves `store` forward by the program's moves for its kind, and returns the leaf's result: `left`, the version that the store was left at, and `found`, the version that it was found at, none where no store was there and no move had been made of it, since the store was made here; where another made and moved it meanwhile, `found` is the version that the other left.
///
/// A `postgres` store is moved on a runtime of its own, by [`run`], which lets it go with its connections before this returns.
///
/// # Errors
///
/// The program's refusal of the store's reason, made from what the crate `store` gives, or what the system answered where it gives no runtime.
pub(crate) fn migrated(store: &AnyStore) -> Result<Migrated, NotMigrated> {
    let refused = |refusal| NotMigrated::Refused(ProgramRefusal::from(refusal));
    match store {
        AnyStore::Sqlite(store) => {
            let opened = store::migrate(store, MOVES, store::BUSY).map_err(refused)?;
            Ok(Migrated {
                left: opened.left,
                found: opened.found,
            })
        }
        AnyStore::Postgres(store) => run(store::migrate_database(store, moves))
            .map_err(NotMigrated::Unrun)?
            .map_err(refused),
    }
}

/// Returns what `work` gives, run on a runtime of one thread with its sockets and its clock, which is made here, and let go with whatever `work` has open before this returns: what `migrate` does of a `postgres` store, and what a server does of one before it listens.
///
/// # Errors
///
/// What the system answered where it gives no runtime.
pub(crate) fn run<T>(work: impl Future<Output = T>) -> io::Result<T> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let given = runtime.block_on(work);
    // A lookup of the host's name that does not end holds a thread of the runtime's past
    // `store.timeout`: the runtime is let go without waiting for it.
    runtime.shutdown_background();
    Ok(given)
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use super::run;

    /// The runtime of a `postgres` store is let go without waiting for a thread of its own, so that a lookup of the host's name that does not end holds `migrate` no longer than `store.timeout` says (settings §2).
    ///
    /// Scenario: work starts a thread of the runtime's, which waits to be told to end, and gives its value once that thread runs; then the thread is told. Untold, it ends by itself after 30 seconds, so that the test ends where the runtime waits for it; the time is that long so that a machine that stalls before the thread is told does not let it end first.
    ///
    /// Expected behavior:
    /// - what the work gives is returned;
    /// - the thread is there to be told, so it was not waited for.
    #[test]
    fn a_runtime_is_let_go_without_waiting_for_a_thread_of_its_own() {
        let (end, told) = channel();

        let given = run(async {
            let (runs, running) = channel();
            tokio::task::spawn_blocking(move || {
                runs.send(()).unwrap();
                told.recv_timeout(Duration::from_secs(30))
            });
            running.recv().unwrap();
            7
        });

        assert_eq!(given.unwrap(), 7);
        assert_eq!(end.send(()), Ok(()));
    }
}
