// SPDX-License-Identifier: Apache-2.0
//! A wrapper of runs' tables in SQLite, in memory, which a runner's task is handed: it counts the calls of each method, plants an answer at the call that a test names (`plants.rs`), ends the server by force at the write that a test names, before the tables keep it or after they kept it and before it is answered, and notes each write that the tables keep, in the order kept. A wrapper made again over the same tables is the store as a server that starts again finds it.

use std::collections::BTreeMap;
use std::future::{Future, pending};
use std::num::NonZeroU64;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use access::Space;
use at_once::at_once;
use graphs::{KindAndVersion, WorkflowName};
use kept_live_runs::{
    HandOut, KeptAttempt, KeptLiveRuns, LiveRun, NotFired, NotHandedOut, NotRead, NotSettled,
    NotStepped, Occurrences, ReadyAttempts, StepWrite, Timers, Write,
};
use kept_runs::{Keep, KeptParts, KeptRuns, KeptStart, NotKept};
use runs::record::RecordWrite;
use runs::{AttemptKey, Command, Instant, MaxJobs, RunId, Settled, StartKey, TimerKey};
use runs_sqlite::{MAKE_TABLES, Tables};
use tokio::sync::Notify;

use crate::plants::{Ending, Method, Plant, Written, astray};

/// Returns what `held` holds. A test that panicked while it held it left nothing half written, so what it left is read as it stands.
fn held<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The wrapper.
pub(crate) struct Store {
    /// The tables, which a wrapper made again over them shares.
    tables: Arc<Tables>,
    /// Each write kept, in the order kept, which a wrapper made again over the tables shares.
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
        let mut connection = sqlite::memory().unwrap();
        sqlite::forward(&mut connection, &[MAKE_TABLES]).unwrap();
        Self::sharing(Arc::new(Tables::new(connection)), Arc::default(), None)
    }
}

impl Store {
    /// Returns a wrapper of `tables` that notes each write in `log`, with nothing planted.
    fn sharing(
        tables: Arc<Tables>,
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

    /// Returns a wrapper over the same tables, which notes each write in the same log, with no call counted and nothing planted.
    pub(crate) fn again(&self) -> Self {
        Self::sharing(Arc::clone(&self.tables), Arc::clone(&self.log), None)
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

    /// Returns each write kept, in the order kept.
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

    /// Makes the write `call`, notes it as `kept` gives it where the tables kept it, and returns its answer; none where the server is ended at it, or was ended.
    fn write<T>(
        &self,
        call: impl FnOnce() -> T,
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
        let answer = call();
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

    /// Returns `read`'s answer, which the tables give at once; none where the server was ended.
    fn read<T>(&self, read: impl Future<Output = T>) -> Option<T> {
        if self.was_ended() {
            return None;
        }
        at_once(read)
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

/// Returns a write that the tables kept of `run` by `method`, which is not a step.
fn not_a_step(method: Method, run: &RunId) -> Written {
    Written {
        method,
        run: run.clone(),
        taken: None,
        commands: Vec::new(),
        ends: false,
        polled: 0,
    }
}

/// Returns the commands that `step`'s writes carry out, in their order.
fn commands(step: &StepWrite) -> Vec<Command> {
    (step.writes().iter())
        .map(|write| match write {
            Write::Attempt(attempt) => Command::Run((**attempt).clone()),
            Write::Timer { key, at } => Command::SetTimer {
                key: key.clone(),
                at: *at,
            },
        })
        .collect()
}

impl KeptRuns for Store {
    fn named(
        &self,
        space: &Space,
        workflow: &WorkflowName,
        key: &StartKey,
    ) -> impl Future<Output = Result<Option<RunId>, kept_runs::NotRead>> + Send {
        if let Some(plant) = self.planted(Method::Named) {
            astray(Method::Named, &plant);
        }
        answer_or_never(self.read(self.tables.named(space, workflow, key)))
    }

    fn start(
        &self,
        space: &Space,
        start: &KeptStart,
    ) -> impl Future<Output = Result<Keep, NotKept>> + Send {
        if let Some(plant) = self.planted(Method::Start) {
            astray(Method::Start, &plant);
        }
        answer_or_never(self.read(self.tables.start(space, start)))
    }

    fn parts(
        &self,
        space: &Space,
        run: &RunId,
        after: Option<NonZeroU64>,
    ) -> impl Future<Output = Result<Option<KeptParts>, kept_runs::NotRead>> + Send {
        let read = self.read(self.tables.parts(space, run, after));
        let answer = match self.planted(Method::Parts) {
            Some(Plant::PartsUnread(not_read)) => Some(Err(not_read)),
            Some(Plant::PartsDamaged) => read.map(|read| {
                read.map(|kept| {
                    kept.map(|mut kept| {
                        if let Some(first) = kept.parts.first_mut() {
                            first.text = "[]".to_owned();
                        }
                        kept
                    })
                })
            }),
            Some(Plant::RevisionNamed { was, named }) => read.map(|read| {
                read.map(|kept| {
                    kept.map(|mut kept| {
                        for part in &mut kept.parts {
                            part.text = part.text.replace(was.as_str(), named.as_str());
                        }
                        kept
                    })
                })
            }),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::Unread(_)
                | Plant::StartedDropped),
            ) => astray(Method::Parts, &plant),
            None => read,
        };
        answer_or_never(answer)
    }

    fn write(
        &self,
        space: &Space,
        run: &RunId,
        write: &RecordWrite,
    ) -> impl Future<Output = Result<(), NotKept>> + Send {
        if let Some(plant) = self.planted(Method::Write) {
            astray(Method::Write, &plant);
        }
        answer_or_never(self.read(self.tables.write(space, run, write)))
    }
}

impl KeptLiveRuns for Store {
    fn live(&self) -> impl Future<Output = Result<Vec<LiveRun>, NotRead>> + Send {
        let answer = match self.planted(Method::Live) {
            Some(Plant::Unread(not_read)) => Some(Err(not_read)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::PartsUnread(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped),
            ) => astray(Method::Live, &plant),
            None => self.read(self.tables.live()),
        };
        answer_or_never(answer)
    }

    fn occurrences(
        &self,
        space: &Space,
        run: &RunId,
    ) -> impl Future<Output = Result<Occurrences, NotRead>> + Send {
        let read = self.read(self.tables.occurrences(space, run));
        let answer = match self.planted(Method::Occurrences) {
            Some(Plant::Unread(not_read)) => Some(Err(not_read)),
            Some(Plant::StartedDropped) => read.map(|read| {
                read.map(|mut occurrences| {
                    (occurrences.recorded).retain(|recorded| recorded.number != NonZeroU64::MIN);
                    occurrences
                })
            }),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::PartsUnread(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }),
            ) => astray(Method::Occurrences, &plant),
            None => read,
        };
        answer_or_never(answer)
    }

    fn step(
        &self,
        space: &Space,
        step: &StepWrite,
    ) -> impl Future<Output = Result<(), NotStepped>> + Send {
        let answer = match self.planted(Method::Step) {
            Some(Plant::Stepped(not_stepped)) => Some(Err(not_stepped)),
            Some(
                plant @ (Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::Unread(_)
                | Plant::PartsUnread(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped),
            ) => astray(Method::Step, &plant),
            None => self.write(
                || at_once(self.tables.step(space, step)).unwrap(),
                |answer| {
                    answer.is_ok().then(|| Written {
                        method: Method::Step,
                        run: step.record().run().clone(),
                        taken: Some(step.taken()),
                        commands: commands(step),
                        ends: step.record().record().ends,
                        polled: 0,
                    })
                },
            ),
        };
        answer_or_never(answer)
    }

    fn record_settled(
        &self,
        space: &Space,
        run: &RunId,
        key: &AttemptKey,
        settled: &Settled,
        now: Instant,
    ) -> impl Future<Output = Result<NonZeroU64, NotSettled>> + Send {
        let answer = match self.planted(Method::RecordSettled) {
            Some(Plant::Settled(not_settled)) => Some(Err(not_settled)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Unread(_)
                | Plant::PartsUnread(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped),
            ) => astray(Method::RecordSettled, &plant),
            None => self.write(
                || at_once(self.tables.record_settled(space, run, key, settled, now)).unwrap(),
                |answer| {
                    answer
                        .is_ok()
                        .then(|| not_a_step(Method::RecordSettled, run))
                },
            ),
        };
        answer_or_never(answer)
    }

    fn record_fired(
        &self,
        space: &Space,
        run: &RunId,
        key: &TimerKey,
        now: Instant,
    ) -> impl Future<Output = Result<NonZeroU64, NotFired>> + Send {
        let answer = match self.planted(Method::RecordFired) {
            Some(Plant::Fired(not_fired)) => Some(Err(not_fired)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Settled(_)
                | Plant::Unread(_)
                | Plant::PartsUnread(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped),
            ) => astray(Method::RecordFired, &plant),
            None => self.write(
                || at_once(self.tables.record_fired(space, run, key, now)).unwrap(),
                |answer| answer.is_ok().then(|| not_a_step(Method::RecordFired, run)),
            ),
        };
        answer_or_never(answer)
    }

    fn timers(&self, until: Instant) -> impl Future<Output = Result<Timers, NotRead>> + Send {
        let answer = match self.planted(Method::Timers) {
            Some(Plant::Unread(not_read)) => Some(Err(not_read)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::PartsUnread(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped),
            ) => astray(Method::Timers, &plant),
            None => self.read(self.tables.timers(until)),
        };
        answer_or_never(answer)
    }

    fn ready_attempts(
        &self,
        space: &Space,
        kinds: &[KindAndVersion],
        now: Instant,
        at_most: MaxJobs,
        leaving_out: &[RunId],
    ) -> impl Future<Output = Result<ReadyAttempts, NotRead>> + Send {
        let answer = match self.planted(Method::ReadyAttempts) {
            Some(Plant::Unread(not_read)) => Some(Err(not_read)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::PartsUnread(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped),
            ) => astray(Method::ReadyAttempts, &plant),
            None => {
                let read = self
                    .tables
                    .ready_attempts(space, kinds, now, at_most, leaving_out);
                self.read(read)
            }
        };
        answer_or_never(answer)
    }

    fn attempt(
        &self,
        space: &Space,
        key: &AttemptKey,
    ) -> impl Future<Output = Result<Option<KeptAttempt>, NotRead>> + Send {
        let answer = match self.planted(Method::Attempt) {
            Some(Plant::Unread(not_read)) => Some(Err(not_read)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::PartsUnread(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped),
            ) => astray(Method::Attempt, &plant),
            None => self.read(self.tables.attempt(space, key)),
        };
        answer_or_never(answer)
    }

    fn hand_out(
        &self,
        space: &Space,
        hand_out: &HandOut,
    ) -> impl Future<Output = Result<(), NotHandedOut>> + Send {
        let answer = match self.planted(Method::HandOut) {
            Some(Plant::HandedOut(not_handed_out)) => Some(Err(not_handed_out)),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::Unread(_)
                | Plant::PartsUnread(_)
                | Plant::PartsDamaged
                | Plant::RevisionNamed { was: _, named: _ }
                | Plant::StartedDropped),
            ) => astray(Method::HandOut, &plant),
            None => self.write(
                || at_once(self.tables.hand_out(space, hand_out)).unwrap(),
                |answer| {
                    answer
                        .is_ok()
                        .then(|| not_a_step(Method::HandOut, hand_out.record().run()))
                },
            ),
        };
        answer_or_never(answer)
    }
}
