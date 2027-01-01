// SPDX-License-Identifier: Apache-2.0
//! What the runner issues for each command of a step (Temporal runner §4, §5), as the runner's own plain values: an activity for a `run`, but for the work of a mounted process, whose program it starts (Temporal runner §6), a timer for a `set_timer`, the cancel of a mounted process's program for a `cancel`, and the program's end for a `finish`; and the trace that the program writes of its draw for a job's argument.

use std::collections::BTreeMap;
use std::num::{NonZeroU64, NonZeroU128};
use std::time::Duration;

use access::Space;
use check::Graph;
use graphs::{KindAndVersion, KindName};
use machine::is_mounted;
use runs::{
    Attempt, AttemptKey, Command, Firing, Instant, Job, JobKey, LOST_AFTER, RunId, TimerKey,
    trace_of,
};
use serde_json::{Map, Value};

use crate::{ActivityId, ProgramId};

/// What the runner issues for one command of a step (Temporal runner §4).
#[derive(Clone, Debug, PartialEq)]
pub enum Issued {
    /// An activity, for a `run` of an effect's work.
    Activity(Box<Activity>),
    /// The start of a program that its author wrote, for a `run` of a mounted process's work (Temporal runner §6).
    Mounted(Box<Mounted>),
    /// A timer of Temporal's until an instant, for a `set_timer`. Temporal takes no id for it: the key is the program's own, which names the `timer_fired` that the timer's end gives.
    Timer {
        /// The timer's key.
        key: TimerKey,
        /// The instant at which the timer ends.
        at: Instant,
    },
    /// The cancel of the program of the mounted process whose job's key it holds, for a `cancel`: the machine asks it for the work of a mounted process alone.
    Cancel(JobKey),
    /// The end of the program, for a `finish`, once its last write of the record is answered (Temporal runner §8). The record holds how the run ended.
    End,
}

/// The activity of one attempt at a firing's work (Temporal runner §5): the attempt, the run and the space that it is of, and the queue that its job goes to. Each of its options is read through a function of its own, worked out from the attempt, and the two that are the same for every activity are its constants, [`Activity::HEARTBEAT`] and [`Activity::MAXIMUM_ATTEMPTS`].
#[derive(Clone, Debug, PartialEq)]
pub struct Activity {
    /// The attempt, as the step that asked for it wrote it.
    attempt: Attempt,
    /// The run's space.
    space: Space,
    /// The run's id.
    run: RunId,
    /// The queue of the namespace of the attempt's kind ([`Queues::of`]).
    queue: String,
}

impl Activity {
    /// How long an activity may go with no heartbeat: [`LOST_AFTER`], the 90 seconds with no beat past which the runner settles it as `attempt.lost` (worker §4).
    pub const HEARTBEAT: Duration = LOST_AFTER;

    /// How many attempts of Temporal's an activity has: one, since whether there is another attempt is the machine's to decide, and each is a new activity under the next attempt's key (Temporal runner §5).
    pub const MAXIMUM_ATTEMPTS: u32 = 1;

    /// Returns the attempt's key, which names the `attempt_settled` that the activity's outcome gives.
    #[must_use]
    pub const fn key(&self) -> &AttemptKey {
        &self.attempt.key
    }

    /// Returns the activity's id, made from the attempt's key ([`ActivityId::of_key`]).
    #[must_use]
    pub fn id(&self) -> ActivityId {
        ActivityId::of_key(&self.attempt.key.0)
    }

    /// Returns the queue of the namespace of the attempt's kind ([`Queues::of`]).
    #[must_use]
    pub fn queue(&self) -> &str {
        &self.queue
    }

    /// Returns the activity's type: the kind as a node writes it, such as `shop.refund@1`.
    #[must_use]
    pub fn type_name(&self) -> String {
        KindAndVersion::of(&self.attempt.kind, &self.attempt.version).0
    }

    /// Returns the instant before which the attempt must not start: where it is later than the program's time, the program waits for a timer first.
    #[must_use]
    pub const fn not_before(&self) -> Instant {
        self.attempt.not_before
    }

    /// Returns how long the activity may wait for a worker to start it: the attempt's `timeout_seconds`, past which the runner settles it as `attempt.no_worker` (worker §4).
    #[must_use]
    pub fn schedule_to_start(&self) -> Duration {
        self.timeout()
    }

    /// Returns how long the activity may run once a worker started it: the attempt's `timeout_seconds`, past which the runner settles it as `attempt.timed_out` (worker §4).
    #[must_use]
    pub fn start_to_close(&self) -> Duration {
        self.timeout()
    }

    /// Returns the activity's one argument, for the trace `trace` under which the runner issues the activity: the job that a worker is handed (worker §2), as [`Job::handed_out`] makes it, an object of its members in their order, without `deadline`, which the worker's library reads from Temporal (Temporal runner §5).
    ///
    /// None where `serde_json` writes the job as no object that holds `deadline`, which it does for none: a job is written as such an object, and holds texts, numbers, lists and objects whose keys are texts.
    #[must_use]
    pub fn argument(&self, trace: &str) -> Option<Value> {
        handed(&self.space, &self.run, &self.attempt, trace).map(Value::Object)
    }

    /// Returns the attempt's `timeout_seconds`, which both of the activity's limits are.
    fn timeout(&self) -> Duration {
        self.attempt.timeout()
    }
}

/// The program of the work of a mounted process (Temporal runner §6): the one attempt at it, the run and the space that it is of, and the queue that its program goes to. What Temporal is told of it is read through a function each.
#[derive(Clone, Debug, PartialEq)]
pub struct Mounted {
    /// The attempt, as the step that asked for it wrote it.
    attempt: Attempt,
    /// The run's space.
    space: Space,
    /// The run's id.
    run: RunId,
    /// The queue of the namespace of the attempt's kind ([`Queues::of`]).
    queue: String,
}

impl Mounted {
    /// Returns the attempt's key, which names the `attempt_settled` that the program's end or its deadline gives.
    #[must_use]
    pub const fn attempt(&self) -> &AttemptKey {
        &self.attempt.key
    }

    /// Returns the job's key, by which the program's signals name it.
    #[must_use]
    pub const fn job(&self) -> &JobKey {
        &self.attempt.job
    }

    /// Returns the firing whose work the program does, which each of its emissions is of.
    #[must_use]
    pub fn firing(&self) -> Firing {
        Firing {
            node: self.attempt.node.clone(),
            tag: self.attempt.tag.clone(),
        }
    }

    /// Returns the program's id, made from the run's program's and the job's key ([`ProgramId::mounted`]).
    #[must_use]
    pub fn id(&self) -> ProgramId {
        ProgramId::mounted(&self.space, &self.run, &self.attempt.job)
    }

    /// Returns the queue of the namespace of the attempt's kind ([`Queues::of`]).
    #[must_use]
    pub fn queue(&self) -> &str {
        &self.queue
    }

    /// Returns the program's type: the kind as a node writes it, such as `shop.pack@1`.
    #[must_use]
    pub fn type_name(&self) -> String {
        KindAndVersion::of(&self.attempt.kind, &self.attempt.version).0
    }

    /// Returns how long the job may take: the attempt's `timeout_seconds`, which is Temporal's limit on the program from its start to its last end, however often it continues as new, and past which the runner settles the attempt as `attempt.timed_out`.
    #[must_use]
    pub fn limit(&self) -> Duration {
        self.attempt.timeout()
    }

    /// Returns the program's one argument, for the trace `trace` under which the runner starts it: what an activity's argument is ([`Activity::argument`]), without `attempt`, since the work of a mounted process is tried once.
    ///
    /// None where an activity's would be none, which is so of no attempt.
    #[must_use]
    pub fn argument(&self, trace: &str) -> Option<Value> {
        let mut written = handed(&self.space, &self.run, &self.attempt, trace)?;
        written.shift_remove("attempt")?;
        Some(Value::Object(written))
    }
}

/// Returns the members of the job that a worker is handed for `attempt`, an attempt of the run `run` of `space` asked for under `trace` (worker §2), in their order, without `deadline`, as [`Activity::argument`] says.
fn handed(
    space: &Space,
    run: &RunId,
    attempt: &Attempt,
    trace: &str,
) -> Option<Map<String, Value>> {
    // A deadline that is taken out below, since a job holds one and an argument none.
    let deadline = attempt.not_before;
    let job = Job::handed_out(space, run, attempt, deadline, trace.to_owned());
    let mut written = match serde_json::to_value(job).ok()? {
        Value::Object(written) => written,
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
            return None;
        }
    };
    written.shift_remove("deadline")?;
    Some(written)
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

    /// Returns the server's queue, on which a run's program, the server's own activities and the jobs of kinegraph's own kinds go.
    #[must_use]
    pub fn server(&self) -> &str {
        &self.server
    }

    /// Returns the queue of a job of the kind `kind` in `space`: the server's queue for one of kinegraph's own kinds, which has no namespace; the name that the settings give the kind's namespace, with each `{space}` in it written as the space's name; and the namespace's own name where the settings name none.
    #[must_use]
    pub fn of(&self, kind: &KindName, space: &Space) -> String {
        let Some(namespace) = kind.namespace() else {
            return self.server.clone();
        };
        match self.of_namespace.get(namespace) {
            Some(name) => name.replace(runs::SPACE_IN_A_QUEUE, space.as_str()),
            None => namespace.to_owned(),
        }
    }
}

/// Returns what the runner issues for `command`, a command of a step of the run `run` of `graph` in `space`, whose jobs go to `queues` (Temporal runner §4, §5, §6).
#[must_use]
pub fn issued(
    command: &Command,
    graph: &Graph,
    space: &Space,
    run: &RunId,
    queues: &Queues,
) -> Issued {
    match command {
        Command::Run(attempt) if is_mounted(graph, attempt) => Issued::Mounted(Box::new(Mounted {
            attempt: attempt.clone(),
            space: space.clone(),
            run: run.clone(),
            queue: queues.of(&attempt.kind, space),
        })),
        Command::Run(attempt) => Issued::Activity(Box::new(Activity {
            attempt: attempt.clone(),
            space: space.clone(),
            run: run.clone(),
            queue: queues.of(&attempt.kind, space),
        })),
        Command::SetTimer { key, at } => Issued::Timer {
            key: key.clone(),
            at: *at,
        },
        Command::Cancel { key } => Issued::Cancel(key.clone()),
        Command::Finish { key: _, ended: _ } => Issued::End,
    }
}

/// Returns the trace of a job that the program writes of its draw of three random numbers, `draw`, as [`trace_of`] writes it: the trace's id of the first two, the first its high half, and the parent's id of the third. A low half or a parent's id of zero is written as 1, so that neither id is zero, and the same draw always gives the same text, which a history keeps in the job's argument. It is public so that a test holds the program's text of one draw.
#[must_use]
pub fn trace_of_draw(draw: [u64; 3]) -> String {
    let [high, low, parent] = draw;
    let trace_id = (u128::from(high) << 64) | u128::from(low.max(1));
    trace_of(
        NonZeroU128::new(trace_id).unwrap_or(NonZeroU128::MIN),
        NonZeroU64::new(parent).unwrap_or(NonZeroU64::MIN),
    )
}
