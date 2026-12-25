// SPDX-License-Identifier: Apache-2.0
//! What the runner asks of Temporal for each command of a step (Temporal runner §4, §5), as the runner's own plain values: an activity for a `run`, a timer for a `set_timer`, and the program's end for a `finish`.

use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::time::Duration;

use access::Space;
use graphs::{KindAndVersion, KindName};
use runs::{Attempt, AttemptKey, Command, Instant, Job, JobKey, LOST_AFTER, RunId, TimerKey, Work};
use serde_json::Value;

use crate::ActivityId;

/// How many attempts of Temporal's an activity has: one, since whether there is another attempt is the machine's to decide, and each is a new activity under the next attempt's key (Temporal runner §5).
pub const MAXIMUM_ATTEMPTS: u32 = 1;

/// What the runner asks of Temporal for one command of a step (Temporal runner §4).
#[derive(Clone, Debug, PartialEq)]
pub enum Asked {
    /// An activity, for a `run`.
    Activity(Box<Activity>),
    /// A timer of Temporal's until an instant, for a `set_timer`. Temporal takes no id for it: the key is the program's own, which names the `timer_fired` that the timer's end gives.
    Timer {
        /// The timer's key.
        key: TimerKey,
        /// The instant at which the timer ends.
        at: Instant,
    },
    /// The end of the program, for a `finish`, once its last write of the record is answered (Temporal runner §8). The record holds how the run ended.
    End,
}

/// The activity of one attempt at a firing's work (Temporal runner §5).
#[derive(Clone, Debug, PartialEq)]
pub struct Activity {
    /// The attempt's key, which names the `attempt_settled` that the activity's outcome gives.
    pub key: AttemptKey,
    /// The activity's id, made from the attempt's key ([`ActivityId::of_key`]).
    pub id: ActivityId,
    /// The queue of the namespace of the attempt's kind ([`Queues::of`]).
    pub queue: String,
    /// The activity's type: the kind as a node writes it, such as `shop.refund@1`.
    pub type_name: String,
    /// The instant before which the attempt must not start: where it is later than the program's time, the program waits for a timer first.
    pub not_before: Instant,
    /// How long the activity may wait for a worker to start it: the attempt's `timeout_seconds`, past which the runner settles it as `attempt.no_worker` (worker §4).
    pub schedule_to_start: Duration,
    /// How long the activity may run once a worker started it: the attempt's `timeout_seconds`, past which the runner settles it as `attempt.timed_out` (worker §4).
    pub start_to_close: Duration,
    /// How long the activity may go with no heartbeat: [`LOST_AFTER`], the 90 seconds with no beat past which the runner settles it as `attempt.lost` (worker §4).
    pub heartbeat: Duration,
    /// The job's key.
    job: JobKey,
    /// The attempt's number.
    attempt: NonZeroU32,
    /// The run's space.
    space: Space,
    /// The work that the attempt is for.
    work: Work,
}

impl Activity {
    /// Returns the activity's one argument, for the trace `trace` under which the runner asked for the attempt: an object with the members of the job that a worker is handed (worker §2), in their order, without `deadline`, which the worker's library reads from Temporal (Temporal runner §5).
    ///
    /// None where `serde_json` writes the job as no object that holds `deadline`, which it does for none: a job is written as such an object, and holds texts, numbers, lists and objects whose keys are texts.
    #[must_use]
    pub fn argument(&self, trace: &str) -> Option<Value> {
        let job = Job {
            key: self.job.clone(),
            attempt: self.attempt,
            space: self.space.clone(),
            work: self.work.clone(),
            // A deadline that is taken out below, since a job holds one and the argument none.
            deadline: self.not_before,
            trace: trace.to_owned(),
        };
        let mut written = serde_json::to_value(job).ok()?;
        written.as_object_mut()?.shift_remove("deadline")?;
        Some(written)
    }
}

/// The queues on which the runner asks for jobs (Temporal runner §5, settings §2): the server's queue, and the queue of each namespace of kinds that the settings name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Queues {
    /// The server's queue, on which the jobs of kinegraph's own kinds go.
    server: String,
    /// The queue's name of each namespace that the settings name, by the namespace. `{space}` in a name stands for the job's space.
    of_namespace: BTreeMap<String, String>,
}

impl Queues {
    /// Returns the queues whose server's queue is `server`, and whose namespaces' queues are `of_namespace`, each by its namespace.
    #[must_use]
    pub const fn new(server: String, of_namespace: BTreeMap<String, String>) -> Self {
        Self {
            server,
            of_namespace,
        }
    }

    /// Returns the queue of a job of the kind `kind` in `space`: the server's queue for one of kinegraph's own kinds, which has no namespace; the name that the settings give the kind's namespace, with each `{space}` in it written as the space's name; and the namespace's own name where the settings name none.
    #[must_use]
    pub fn of(&self, kind: &KindName, space: &Space) -> String {
        let Some(namespace) = kind.namespace() else {
            return self.server.clone();
        };
        match self.of_namespace.get(namespace) {
            Some(name) => name.replace("{space}", space.as_str()),
            None => namespace.to_owned(),
        }
    }
}

/// Returns what the runner asks of Temporal for `command`, a command of a step of the run `run` of `space`, whose jobs go to `queues` (Temporal runner §4, §5).
#[must_use]
pub fn asked(command: &Command, space: &Space, run: &RunId, queues: &Queues) -> Asked {
    match command {
        Command::Run(attempt) => Asked::Activity(Box::new(activity(attempt, space, run, queues))),
        Command::SetTimer { key, at } => Asked::Timer {
            key: key.clone(),
            at: *at,
        },
        Command::Finish { key: _, ended: _ } => Asked::End,
    }
}

/// Returns the activity of `attempt`, an attempt of the run `run` of `space`, whose jobs go to `queues`: its id from its key, its type and its queue from its kind, both of its limits its `timeout_seconds`, its heartbeat's [`LOST_AFTER`], and the work as its step wrote it, which names no connection (Temporal runner §5).
fn activity(attempt: &Attempt, space: &Space, run: &RunId, queues: &Queues) -> Activity {
    let timeout = Duration::from_secs(u64::from(attempt.timeout_seconds.get()));
    Activity {
        key: attempt.key.clone(),
        id: ActivityId::of_key(&attempt.key.0),
        queue: queues.of(&attempt.kind, space),
        type_name: KindAndVersion::of(&attempt.kind, &attempt.version).0,
        not_before: attempt.not_before,
        schedule_to_start: timeout,
        start_to_close: timeout,
        heartbeat: LOST_AFTER,
        job: attempt.job.clone(),
        attempt: attempt.attempt,
        space: space.clone(),
        work: Work::Effect {
            kind: attempt.kind.clone(),
            version: attempt.version.clone(),
            run: run.clone(),
            node: attempt.node.clone(),
            tag: attempt.tag.clone(),
            config: attempt.config.clone(),
            connection: None,
            secrets: attempt.secrets.clone(),
        },
    }
}
