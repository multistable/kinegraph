// SPDX-License-Identifier: Apache-2.0
//! A wrapper of runs' tables, in SQLite in memory or in the schema of a Postgres database (`kept/tables.rs`), which a runner's task is handed: it counts the calls of each method, plants an answer at the call that a test names (`plants.rs`), ends the server by force at the write that a test names, before the tables keep it or after they kept it and before it is answered, and notes each write that the tables keep but a beat, which names no run, in the order kept. A wrapper made again over the same tables is the store as a server that starts again finds it. Its calls of the port that keeps the runs are `kept/records.rs`'s, and those of the port that keeps the live runs `kept/live.rs`'s. Which of the two a case's servers have, `kept/over.rs` says. How many times a run of each of the runners' suite's cases calls each method, `kept/calls.rs` holds.

use std::collections::BTreeMap;
use std::future::{Future, pending};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use postgres::Database;
use tokio::sync::Notify;

use crate::plants::{Ending, Method, Plant, Written};

mod calls;
mod live;
mod over;
mod records;
mod tables;

pub(crate) use self::calls::calls_as_the_table_says;
pub(crate) use self::over::Over;
use self::tables::Tables;

/// Returns what `held` holds. A test that panicked while it held it left nothing half written, so what it left is read as it stands.
fn held<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The wrapper.
pub(crate) struct Store {
    /// The tables, which a wrapper made again finds as a server that starts again does.
    tables: Tables,
    /// Each write kept but a beat, in the order kept, which a wrapper made again over the tables shares.
    log: Arc<Mutex<Vec<Written>>>,
    /// How many times each method was called.
    calls: Mutex<BTreeMap<Method, u32>>,
    /// Each answer planted, by its method and the number of its call.
    plants: Mutex<Vec<(Method, u32, Plant)>>,
    /// How many writes were asked.
    writes: Mutex<u32>,
    /// The write at which the server is ended, and where.
    ending: Mutex<Option<(u32, Ending)>>,
    /// Whether the server was ended.
    ended: AtomicBool,
    /// What tells a test that the server was ended.
    told: Notify,
    /// A counter that another task of the runtime moves at each of its polls, where the test gave one.
    counter: Option<Arc<AtomicU64>>,
}

impl Default for Store {
    fn default() -> Self {
        Self::sharing(Tables::in_memory(), Arc::default(), None)
    }
}

impl Store {
    /// Returns a wrapper of `tables` that notes each write in `log`, with nothing planted.
    fn sharing(
        tables: Tables,
        log: Arc<Mutex<Vec<Written>>>,
        counter: Option<Arc<AtomicU64>>,
    ) -> Self {
        Self {
            tables,
            log,
            calls: Mutex::default(),
            plants: Mutex::default(),
            writes: Mutex::new(0),
            ending: Mutex::new(None),
            ended: AtomicBool::new(false),
            told: Notify::new(),
            counter,
        }
    }

    /// Returns a wrapper over runs' tables in the schema of `database`, as they stand, through a pool of its own, with nothing noted and nothing planted.
    pub(crate) fn in_schema(database: &Database) -> Self {
        Self::sharing(Tables::in_schema(database), Arc::default(), None)
    }

    /// Returns a wrapper over the same tables, which notes each write in the same log, with no call counted and nothing planted.
    pub(crate) fn again(&self) -> Self {
        Self::sharing(self.tables.again(), Arc::clone(&self.log), None)
    }

    /// Returns a wrapper over empty tables that notes, with each write, where `counter` stands.
    pub(crate) fn counting(counter: Arc<AtomicU64>) -> Self {
        let store = Self::default();
        Self::sharing(store.tables, store.log, Some(counter))
    }

    /// Returns the tables, with no wrapper.
    pub(crate) fn tables(&self) -> &Tables {
        &self.tables
    }

    /// Returns whether the tables answer each call in the poll that asks it, as SQLite's do, so that a test never goes on while a call of the runner's task waits; over Postgres a call waits, and a test may.
    pub(crate) const fn answers_at_once(&self) -> bool {
        match self.tables {
            Tables::Sqlite(_) => true,
            Tables::Postgres {
                database: _,
                tables: _,
            } => false,
        }
    }

    /// Plants `plant` at call `number` of `method`, counted from 1 over every call of the wrapper.
    pub(crate) fn plant(&self, method: Method, number: u32, plant: Plant) {
        held(&self.plants).push((method, number, plant));
    }

    /// Ends the server by force at write `number`, counted from 1 over every write of the wrapper, where `ending` says.
    pub(crate) fn end_at(&self, number: u32, ending: Ending) {
        *held(&self.ending) = Some((number, ending));
    }

    /// Returns once the server was ended by force.
    pub(crate) async fn ended(&self) {
        let told = self.told.notified();
        if !self.ended.load(Ordering::SeqCst) {
            told.await;
        }
    }

    /// Returns whether the server was ended by force.
    pub(crate) fn was_ended(&self) -> bool {
        self.ended.load(Ordering::SeqCst)
    }

    /// Returns each write kept but a beat, in the order kept.
    pub(crate) fn written(&self) -> Vec<Written> {
        held(&self.log).clone()
    }

    /// Returns how many times `method` was called.
    pub(crate) fn calls(&self, method: Method) -> u32 {
        held(&self.calls).get(&method).copied().unwrap_or_default()
    }

    /// Counts a call of `method`, and returns what is planted at it, where anything is.
    fn planted(&self, method: Method) -> Option<Plant> {
        let number = {
            let mut calls = held(&self.calls);
            let count = calls.entry(method).or_default();
            *count += 1;
            *count
        };
        let mut plants = held(&self.plants);
        let at = (plants.iter()).position(|(of, at, _)| *of == method && *at == number)?;
        Some(plants.remove(at).2)
    }

    /// Makes the write `call`, which asks the tables nothing until it is polled, notes it as `kept` gives it where the tables kept it, and returns its answer; none where the server is ended at it, or was ended.
    async fn write<T>(
        &self,
        call: impl Future<Output = T>,
        kept: impl FnOnce(&T) -> Option<Written>,
    ) -> Option<T> {
        if self.was_ended() {
            return None;
        }
        let number = {
            let mut writes = held(&self.writes);
            *writes += 1;
            *writes
        };
        let ending = (*held(&self.ending)).filter(|(at, _)| *at == number);
        if ending.is_some_and(|(_, ending)| ending == Ending::Before) {
            self.end();
            return None;
        }
        let answer = call.await;
        if let Some(mut written) = kept(&answer) {
            written.polled =
                (self.counter.as_ref()).map_or(0, |counter| counter.load(Ordering::SeqCst));
            held(&self.log).push(written);
        }
        if ending.is_some() {
            self.end();
            return None;
        }
        Some(answer)
    }

    /// Returns `read`'s answer, a call that asks the tables nothing until it is polled; none where the server was ended before it is asked.
    async fn read<T>(&self, read: impl Future<Output = T>) -> Option<T> {
        if self.was_ended() {
            return None;
        }
        Some(read.await)
    }

    /// Ends the server by force: no call answers from now on, and the test is told.
    fn end(&self) {
        self.ended.store(true, Ordering::SeqCst);
        self.told.notify_waiters();
    }
}

/// Returns a future that gives `answer`, or that never ends where there is none, as a call of a server ended by force.
async fn answer_or_never<T>(answer: Option<T>) -> T {
    match answer {
        Some(answer) => answer,
        None => pending().await,
    }
}
