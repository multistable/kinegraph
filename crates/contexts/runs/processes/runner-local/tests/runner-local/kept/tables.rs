// SPDX-License-Identifier: Apache-2.0
//! runs' tables as the wrapper asks them, of a store of either kind: in SQLite, in memory, which answers each call as it is first polled; or in a schema of a Postgres database, which answers over a connection, so that a call waits. A server that starts again finds them as such a server does: over the one connection in which SQLite's memory lives, or through a pool of connections of its own to the schema.

use std::num::NonZeroU64;
use std::sync::Arc;

use access::Space;
use graphs::{KindAndVersion, WorkflowName};
use kept_live_runs::{
    HandOut, KeptAttempt, KeptLiveRuns, Limits, LiveRun, NotBeaten, NotFired, NotHandedOut,
    NotRecorded, NotSettled, NotStepped, Occurrences, ReadyAttempts, StepWrite, Timers,
};
use kept_runs::{Keep, KeptParts, KeptRuns, KeptStart, NotKept, NotRead};
use postgres::{Database, Pool};
use runs::record::RecordWrite;
use runs::{AttemptKey, Instant, MaxJobs, Message, RunId, Settled, StartKey, TimerKey};
use runs_sqlite::MAKE_TABLES;

/// runs' tables, of a store of either kind.
pub(crate) enum Tables {
    /// In SQLite, in memory.
    Sqlite(Arc<runs_sqlite::Tables>),
    /// In the schema of a Postgres database.
    Postgres {
        /// The database, with the schema.
        database: Database,
        /// The adapter, over a pool of its own.
        tables: Box<runs_postgres::Tables>,
    },
}

impl Tables {
    /// Returns empty tables in SQLite, in memory.
    pub(super) fn in_memory() -> Self {
        let mut connection = sqlite::memory().unwrap();
        sqlite::forward(&mut connection, &[MAKE_TABLES]).unwrap();
        Self::Sqlite(Arc::new(runs_sqlite::Tables::new(connection)))
    }

    /// Returns the tables that the schema of `database` holds, through a pool of their own, which opens no connection until a call takes one.
    pub(super) fn in_schema(database: &Database) -> Self {
        Self::Postgres {
            database: database.clone(),
            tables: Box::new(runs_postgres::Tables::new(Arc::new(
                Pool::new(database).unwrap(),
            ))),
        }
    }

    /// Returns the same tables, as a server that starts again finds them.
    pub(super) fn again(&self) -> Self {
        match self {
            Self::Sqlite(tables) => Self::Sqlite(Arc::clone(tables)),
            Self::Postgres {
                database,
                tables: _,
            } => Self::in_schema(database),
        }
    }
}

impl KeptRuns for Tables {
    async fn named(
        &self,
        space: &Space,
        workflow: &WorkflowName,
        key: &StartKey,
    ) -> Result<Option<RunId>, NotRead> {
        match self {
            Self::Sqlite(tables) => tables.named(space, workflow, key).await,
            Self::Postgres {
                database: _,
                tables,
            } => tables.named(space, workflow, key).await,
        }
    }

    async fn start(&self, space: &Space, start: &KeptStart) -> Result<Keep, NotKept> {
        match self {
            Self::Sqlite(tables) => tables.start(space, start).await,
            Self::Postgres {
                database: _,
                tables,
            } => tables.start(space, start).await,
        }
    }

    async fn parts(
        &self,
        space: &Space,
        run: &RunId,
        after: Option<NonZeroU64>,
    ) -> Result<Option<KeptParts>, NotRead> {
        match self {
            Self::Sqlite(tables) => tables.parts(space, run, after).await,
            Self::Postgres {
                database: _,
                tables,
            } => tables.parts(space, run, after).await,
        }
    }

    async fn write(&self, space: &Space, run: &RunId, write: &RecordWrite) -> Result<(), NotKept> {
        match self {
            Self::Sqlite(tables) => tables.write(space, run, write).await,
            Self::Postgres {
                database: _,
                tables,
            } => tables.write(space, run, write).await,
        }
    }
}

impl KeptLiveRuns for Tables {
    async fn live(&self) -> Result<Vec<LiveRun>, NotRead> {
        match self {
            Self::Sqlite(tables) => tables.live().await,
            Self::Postgres {
                database: _,
                tables,
            } => tables.live().await,
        }
    }

    async fn occurrences(&self, space: &Space, run: &RunId) -> Result<Occurrences, NotRead> {
        match self {
            Self::Sqlite(tables) => tables.occurrences(space, run).await,
            Self::Postgres {
                database: _,
                tables,
            } => tables.occurrences(space, run).await,
        }
    }

    async fn step(&self, space: &Space, step: &StepWrite) -> Result<(), NotStepped> {
        match self {
            Self::Sqlite(tables) => tables.step(space, step).await,
            Self::Postgres {
                database: _,
                tables,
            } => tables.step(space, step).await,
        }
    }

    async fn record_settled(
        &self,
        space: &Space,
        run: &RunId,
        key: &AttemptKey,
        settled: &Settled,
        now: Instant,
    ) -> Result<NonZeroU64, NotSettled> {
        match self {
            Self::Sqlite(tables) => tables.record_settled(space, run, key, settled, now).await,
            Self::Postgres {
                database: _,
                tables,
            } => tables.record_settled(space, run, key, settled, now).await,
        }
    }

    async fn record_fired(
        &self,
        space: &Space,
        run: &RunId,
        key: &TimerKey,
        now: Instant,
    ) -> Result<NonZeroU64, NotFired> {
        match self {
            Self::Sqlite(tables) => tables.record_fired(space, run, key, now).await,
            Self::Postgres {
                database: _,
                tables,
            } => tables.record_fired(space, run, key, now).await,
        }
    }

    async fn record_message(
        &self,
        space: &Space,
        run: &RunId,
        message: &Message,
        now: Instant,
    ) -> Result<NonZeroU64, NotRecorded> {
        match self {
            Self::Sqlite(tables) => tables.record_message(space, run, message, now).await,
            Self::Postgres {
                database: _,
                tables,
            } => tables.record_message(space, run, message, now).await,
        }
    }

    async fn timers(&self, until: Instant) -> Result<Timers, NotRead> {
        match self {
            Self::Sqlite(tables) => tables.timers(until).await,
            Self::Postgres {
                database: _,
                tables,
            } => tables.timers(until).await,
        }
    }

    async fn ready_attempts(
        &self,
        space: &Space,
        kinds: &[KindAndVersion],
        now: Instant,
        at_most: MaxJobs,
        leaving_out: &[RunId],
    ) -> Result<ReadyAttempts, NotRead> {
        match self {
            Self::Sqlite(tables) => {
                (tables.ready_attempts(space, kinds, now, at_most, leaving_out)).await
            }
            Self::Postgres {
                database: _,
                tables,
            } => (tables.ready_attempts(space, kinds, now, at_most, leaving_out)).await,
        }
    }

    async fn attempt(
        &self,
        space: &Space,
        key: &AttemptKey,
    ) -> Result<Option<KeptAttempt>, NotRead> {
        match self {
            Self::Sqlite(tables) => tables.attempt(space, key).await,
            Self::Postgres {
                database: _,
                tables,
            } => tables.attempt(space, key).await,
        }
    }

    async fn hand_out(&self, space: &Space, hand_out: &HandOut) -> Result<(), NotHandedOut> {
        match self {
            Self::Sqlite(tables) => tables.hand_out(space, hand_out).await,
            Self::Postgres {
                database: _,
                tables,
            } => tables.hand_out(space, hand_out).await,
        }
    }

    async fn beat(&self, space: &Space, key: &AttemptKey, at: Instant) -> Result<(), NotBeaten> {
        match self {
            Self::Sqlite(tables) => tables.beat(space, key, at).await,
            Self::Postgres {
                database: _,
                tables,
            } => tables.beat(space, key, at).await,
        }
    }

    async fn limits(&self, until: Instant) -> Result<Limits, NotRead> {
        match self {
            Self::Sqlite(tables) => tables.limits(until).await,
            Self::Postgres {
                database: _,
                tables,
            } => tables.limits(until).await,
        }
    }
}
