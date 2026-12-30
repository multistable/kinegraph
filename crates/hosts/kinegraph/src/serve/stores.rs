// SPDX-License-Identifier: Apache-2.0
//! The server's store, by the kind that its settings name: taken as a server takes it as it starts (versions §3), and each context's tables in it handed to the runner that the settings name, to the calls in a space, and to what asks in which spaces something was deployed.
//!
//! A store is [`Kept`] in one of two ways, by SQLite or in Postgres, and each has its own adapter of each context's port, so whatever is made over the tables is generic over the adapters: the kinds are told apart where the store is taken, where the runner is made, and where a call is answered, here and in `Served::answer`, and nowhere after. Each place matches them both by name, so a third kind breaks the build at each.
//!
//! A `postgres` store is taken on a runtime of its own, which is let go before the server's is made, so that a store that is refused is said before anything listens. The connections that were made there end with it, and the pool makes others on the server's runtime as it is first asked there (`Pool` of `crates/utils/postgres`).

use std::collections::BTreeSet;
use std::pin::Pin;
use std::sync::Arc;

use access::Space;
use deployed_spaces::{DeployedSpaces, NotRead};
use kept_deployments::KeptDeployments;
use kept_live_runs::KeptLiveRuns;
use kept_runs::KeptRuns;
use kept_starts::KeptStarts;
use listen::Holds;
use output::{ProgramRefusal, StoreRefused};
use postgres::Schema;
use runner_local::LocalRunner;
use runner_temporal::{NotAnAddress, Stopped, TemporalRunner};
use runs::{ServerRunner, Whose};
use runs_clock::SystemClock;
use settings::{AnyStore, Mode, Settings};
use starting::{CHECKED_GRAPHS, CheckedGraphs, Waiters};

use super::{Unserved, unrun};
use crate::migrate::{MOVES, moves, run};
use crate::space::{Runner, Served};

/// What the server keeps in its store, by the kind of the store.
pub(crate) enum Kept {
    /// By SQLite, in memory or in a file: each context's tables through a connection of its own to the one database.
    Sqlite(Tables<releases_sqlite::Tables, runs_sqlite::Tables>),
    /// In Postgres: each context's tables through the one pool of the connections to the database.
    Postgres(Tables<releases_postgres::Tables, runs_postgres::Tables>),
}

/// Each context's tables in a store, which the server's calls and its runner share.
pub(crate) struct Tables<D, S> {
    /// releases' tables: what keeps the deployments, and says in which spaces something was deployed.
    pub(crate) releases: Arc<D>,
    /// runs' tables: what keeps the runs.
    pub(crate) runs: Arc<S>,
}

impl DeployedSpaces for Kept {
    /// Returns the spaces that releases' tables hold, of whichever kind.
    async fn spaces(&self) -> Result<BTreeSet<Space>, NotRead> {
        match self {
            Self::Sqlite(tables) => tables.releases.spaces().await,
            Self::Postgres(tables) => tables.releases.spaces().await,
        }
    }
}

/// Returns releases' tables and runs' in the store that `settings` name, which a server in their mode serves as it starts (versions §3), held and then read as the crate `store` holds and reads a store of its kind: held, the store is refused where runs' tables say that the other runner has served it, or, naming none, that it keeps a run, which the local runner alone wrote (local §1, temporal §1); read, it is reached, and made and moved where it is older or not there and the server is in development. Then the server writes its runner where the store names none, and finds whether another server wrote the other runner there meanwhile.
///
/// # Errors
///
/// [`Unserved::Refused`] with the program's refusal of the store's reason, made from what the crate `store` gives of what SQLite or Postgres met, and with `store_refused` and `other_runner` where the store is the other runner's; and [`Unserved::Failed`] where the system gives no runtime to take a `postgres` store on.
pub(crate) fn store(settings: &Settings) -> Result<Kept, Unserved> {
    let runner = match settings.runner() {
        settings::Runner::Local => ServerRunner::Local,
        settings::Runner::Temporal(_) => ServerRunner::Temporal,
    };
    let mode = settings.mode();
    match settings.store() {
        AnyStore::Sqlite(store) => by_sqlite(store, mode, runner).map(Kept::Sqlite),
        AnyStore::Postgres(store) => run(in_postgres(store, mode, runner))
            .map_err(unrun)?
            .map(Kept::Postgres),
    }
    .map_err(Unserved::Refused)
}

/// Takes `store`, which SQLite keeps, as [`store()`] says, for a server in `mode` whose runner is `runner`. It is held through a connection that is given its busy time alone, before it is opened with its settings or moved, and runs' tables are opened through a further connection to it.
///
/// # Errors
///
/// The refusal that [`store::served`] or [`store::Opened::further`] gives, or [`store::Opened::refusal`] of what SQLite met as the runner was written; and `other_runner`.
fn by_sqlite(
    store: &settings::Store,
    mode: Mode,
    runner: ServerRunner,
) -> Result<Tables<releases_sqlite::Tables, runs_sqlite::Tables>, ProgramRefusal> {
    let holding = |unsettled: &mut _| runs_sqlite::runner_read(unsettled, runner).map(of_the_other);
    let opened = store::served(store, MOVES, mode, store::BUSY, holding)?;
    let runs = runs_sqlite::Tables::new(opened.further()?);
    let whose = (runs.runner_written(runner)).map_err(|fault| opened.refusal(fault))?;
    if let Some(why) = of_the_other(Some(whose)) {
        return Err(ProgramRefusal::StoreRefused(why));
    }
    Ok(Tables {
        releases: Arc::new(releases_sqlite::Tables::new(opened.connection)),
        runs: Arc::new(runs),
    })
}

/// Takes the `postgres` store `store`, as [`store()`] says, for a server in `mode` whose runner is `runner`. Both contexts' tables share the one pool of its connections.
///
/// # Errors
///
/// The refusal that [`store::served_database`] gives, or [`store::TakenDatabase::refusal`] of what Postgres met as the runner was written; and `other_runner`.
async fn in_postgres(
    store: &settings::Postgres,
    mode: Mode,
    runner: ServerRunner,
) -> Result<Tables<releases_postgres::Tables, runs_postgres::Tables>, ProgramRefusal> {
    let holding = async |connection, schema: &Schema| {
        let (connection, whose) = runs_postgres::runner_read(connection, schema, runner).await?;
        Ok((connection, of_the_other(whose)))
    };
    let taken = store::served_database(store, moves, mode, holding).await?;
    let runs = runs_postgres::Tables::new(Arc::clone(&taken.pool));
    let written = runs.runner_written(runner).await;
    if let Some(why) = of_the_other(Some(written.map_err(|fault| taken.refusal(fault))?)) {
        return Err(ProgramRefusal::StoreRefused(why));
    }
    Ok(Tables {
        releases: Arc::new(releases_postgres::Tables::new(taken.pool)),
        runs: Arc::new(runs),
    })
}

/// Returns `other_runner`, where the store is the other runner's, as `whose` says it of a store that names its runner or keeps a run, and none where it does neither.
const fn of_the_other(whose: Option<Whose>) -> Option<StoreRefused> {
    match whose {
        Some(Whose::Other) => Some(StoreRefused::OtherRunner),
        Some(Whose::This) | None => None,
    }
}

/// What goes on with the runs of the store, over runs' tables and releases' in it, the map of checked graphs and the server's clock: the local runner's task, or the Temporal runner's serving. Each is kept on the heap, so that neither says which kind of store it goes on over, and the serving, which is large, is not in the server's own future.
pub(crate) enum Going {
    /// The local runner's task, which the server spawns.
    Local(Pin<Box<dyn Future<Output = ()> + Send>>),
    /// The Temporal runner's serving, which the server polls on its own thread.
    Temporal {
        /// The serving, until it is stopped or ends by itself.
        serving: Pin<Box<dyn Future<Output = Result<(), Stopped>>>>,
        /// What stops it.
        stop: runner_temporal::Stop,
    },
}

/// Returns what the calls in a space are answered over `kept`, with `held` requests held open at once, and what goes on with the runs of `kept` over the same tables, map of checked graphs, waiters and clock, as the runner `runner` that the settings name does, once it is spawned or polled.
///
/// # Errors
///
/// [`NotAnAddress`] where the runner is the Temporal runner, and no URL can be written of its address.
pub(crate) fn served(
    kept: Kept,
    held: usize,
    runner: &settings::Runner,
) -> Result<(Served, Going), NotAnAddress> {
    let graphs = Arc::new(CheckedGraphs::new(CHECKED_GRAPHS));
    let waiters = Arc::new(Waiters::default());
    let clock = Arc::new(SystemClock);
    let (runner, going) = match &kept {
        Kept::Sqlite(tables) => going_on(tables, &graphs, &waiters, &clock, runner),
        Kept::Postgres(tables) => going_on(tables, &graphs, &waiters, &clock, runner),
    }?;
    let served = Served {
        kept,
        graphs,
        waiters,
        clock,
        runner,
        holds: Holds::new(held),
    };
    Ok((served, going))
}

/// Returns the runner that `runner` names, made over `tables`, `graphs`, `waiters` and `clock`, and what goes on with the runs through it.
///
/// # Errors
///
/// As [`served`].
fn going_on<D, S>(
    tables: &Tables<D, S>,
    graphs: &Arc<CheckedGraphs>,
    waiters: &Arc<Waiters>,
    clock: &Arc<SystemClock>,
    runner: &settings::Runner,
) -> Result<(Runner, Going), NotAnAddress>
where
    D: KeptDeployments + Send + Sync + 'static,
    S: KeptRuns + KeptLiveRuns + KeptStarts + Send + Sync + 'static,
{
    let (releases, runs) = (Arc::clone(&tables.releases), Arc::clone(&tables.runs));
    let (graphs, waiters) = (Arc::clone(graphs), Arc::clone(waiters));
    let clock = Arc::clone(clock);
    Ok(match runner {
        settings::Runner::Local => {
            let (runner, task) = LocalRunner::new(runs, releases, graphs, waiters, clock);
            (Runner::Local(runner), Going::Local(Box::pin(task.go_on())))
        }
        settings::Runner::Temporal(temporal) => {
            let temporal = temporal.clone();
            let (runner, serving) =
                TemporalRunner::new(temporal, runs, releases, graphs, waiters, clock)?;
            let going = Going::Temporal {
                stop: serving.stop(),
                serving: Box::pin(serving.serve()),
            };
            (Runner::Temporal(runner), going)
        }
    })
}
