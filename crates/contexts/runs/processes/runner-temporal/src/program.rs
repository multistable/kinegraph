// SPDX-License-Identifier: Apache-2.0
//! The program that carries a run, `kinegraph.run` (Temporal runner §2, §3, §4, §8): it reads the run's written start back, takes the revision's graph from the server's map of checked graphs by the run's space and its revision's digest, makes each step of the machine's, issues each step's commands in their order, asks for the record's write after each step that changes it, hears the two signals of the program of a mounted process, takes each message that an update hands it and answers it with what its step made of it (`messages.rs`), and ends once its last write is answered, or once a write is answered as not made, of a run that the store keeps no more as live (Temporal runner §8), and no start or cancel of a mounted process's program (Temporal runner §6), and no update, is unanswered.

mod asking;
mod carried;
mod heard;
mod messages;
mod mounts;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, VecDeque};
use std::error::Error;
use std::sync::Arc;

use access::Space;
use graphs::{Digest, WorkflowName};
use machine::record_at_start;
use runs::{Occurrence, RunId};
use serde_json::{Value, json};
use starting::CheckedGraphs;
use temporalio_common::UntypedActivity;
use temporalio_common::data_converters::RawValue;
use temporalio_macros::{workflow, workflow_methods};
use temporalio_sdk::{SyncWorkflowContext, WorkflowContext, WorkflowResult};
use tokio::sync::mpsc::UnboundedSender;

use self::asking::{raw_of, server_options};
use self::carried::Carried;
use self::heard::Heard;
use self::messages::{Answer, Sent};
use crate::begun::Begun;
use crate::crossing::read;
use crate::open::Open;
use crate::server::START_READ;
use crate::untaken::Untaken;
use crate::{ActivityId, Queues, StepTold};

pub(crate) use self::messages::MESSAGE;

/// The type of the program that carries a run: `kinegraph.run`.
pub const PROGRAM: &str = "kinegraph.run";

/// A revision's graph that a program asks the server to put in its map of checked graphs, since the map did not hold it as the program was carried on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Load {
    /// The run's space.
    pub(crate) space: Space,
    /// The run's workflow.
    pub(crate) workflow: WorkflowName,
    /// The revision's digest.
    pub(crate) revision: Digest,
}

/// The failure of an update's handler as the trait of Temporal's library has it: the library gives the update's sender its text. The program's own failure, whose type says what it is, is [`NoMessage`](messages::NoMessage).
type Failure = Box<dyn Error + Send + Sync>;

/// What Temporal handed a run's program beside the ends of what it asked for.
enum Handed {
    /// A signal of a mounted process's program.
    Signal(Heard),
    /// A message, by an update.
    Message(Sent),
}

/// The program `kinegraph.run`, made by the server's worker of Temporal's for each execution that it carries: the map of checked graphs, the queue of the loads that it asks for, the queues of the jobs, the watcher of its steps, where it has one, the signals and the messages that it was handed and has not taken, and the answers of those messages.
#[workflow]
pub(crate) struct Program {
    /// The server's map of checked graphs.
    graphs: Arc<CheckedGraphs>,
    /// Where it asks for a graph that the map does not hold.
    loads: UnboundedSender<Load>,
    /// The queues on which the jobs go.
    queues: Queues,
    /// Where it tells each step that it makes, where it is watched.
    watcher: Option<UnboundedSender<StepTold>>,
    /// The signals and the messages that it was handed and has not taken, in the order in which it takes them.
    handed: VecDeque<Handed>,
    /// How many messages it was handed.
    sent: u64,
    /// The answer to each message that it took, by the message's number, until the message's update gives it.
    answers: BTreeMap<u64, Answer>,
}

#[workflow_methods(factory_only)]
impl Program {
    /// Carries the run that `argument` names, `{"space", "run"}`, to its end.
    #[run(name = "kinegraph.run")]
    pub(crate) async fn run(
        ctx: &mut WorkflowContext<Self>,
        argument: RawValue,
    ) -> WorkflowResult<RawValue> {
        carry(ctx.clone(), &argument).await
    }

    /// Keeps the signal by which the program of a mounted process says that it emitted, until the run's program takes it.
    #[signal(name = "kinegraph.emission")]
    pub(crate) fn emission(&mut self, _ctx: &mut SyncWorkflowContext<Self>, given: RawValue) {
        (self.handed).push_back(Handed::Signal(Heard::Emission(given)));
    }

    /// Keeps the signal by which the program of a mounted process says that it ended, until the run's program takes it.
    #[signal(name = "kinegraph.ended")]
    pub(crate) fn ended(&mut self, _ctx: &mut SyncWorkflowContext<Self>, given: RawValue) {
        (self.handed).push_back(Handed::Signal(Heard::Ended(given)));
    }

    /// Takes a message for the run, and answers it with what the step that took it made of it.
    ///
    /// # Errors
    ///
    /// Where `given` is no message: nothing was taken.
    #[update(name = "kinegraph.message")]
    pub(crate) async fn message(
        ctx: &mut WorkflowContext<Self>,
        given: RawValue,
    ) -> Result<RawValue, Failure> {
        messages::answered(ctx, given).await.map_err(Failure::from)
    }
}

impl Program {
    /// Returns the program over the map `graphs`, asking for its loads on `loads`, with its jobs on `queues`, telling each step to `watcher` where it is given.
    pub(crate) const fn new(
        graphs: Arc<CheckedGraphs>,
        loads: UnboundedSender<Load>,
        queues: Queues,
        watcher: Option<UnboundedSender<StepTold>>,
    ) -> Self {
        Self {
            graphs,
            loads,
            queues,
            watcher,
            handed: VecDeque::new(),
            sent: 0,
            answers: BTreeMap::new(),
        }
    }
}

/// Returns the argument of the program of the run `run` of `space`, and of the server's activities for it: `{"space", "run"}`.
pub(crate) fn argument(space: &Space, run: &RunId) -> Value {
    json!({"space": space.as_str(), "run": run.0})
}

/// Returns the space and the run that `value`, a program's or an activity's argument, names.
pub(crate) fn named(value: &Value) -> Option<(Space, RunId)> {
    let space = value.get("space")?.as_str()?.parse().ok()?;
    let run = RunId(value.get("run")?.as_str()?.to_owned());
    Some((space, run))
}

/// Carries the run that `argument` names to its end, as the program `ctx`.
async fn carry(ctx: WorkflowContext<Program>, given: &RawValue) -> WorkflowResult<RawValue> {
    let named = read(given).ok().as_ref().and_then(named);
    let Some((space, run)) = named else {
        return untaken(&ctx, Untaken::NoRunNamed).await;
    };
    let reading = ctx.execute_activity(
        UntypedActivity::new(START_READ),
        raw_of(&argument(&space, &run)),
        server_options(&ActivityId::start_read()),
    );
    let answer = match reading.await {
        Ok(answer) => read(&answer).ok(),
        Err(_) => None,
    };
    let Some(answer) = answer else {
        return untaken(&ctx, Untaken::StartUnread).await;
    };
    let Some(written) = answer.get("written").filter(|written| !written.is_null()) else {
        messages::all_over(&ctx, &space, &run).await;
        return Ok(ended());
    };
    let Some(begun) = Begun::read(written) else {
        return untaken(&ctx, Untaken::StartUnread).await;
    };
    let (graphs, loads, queues, watcher) = ctx.state(|program| {
        let graphs = Arc::clone(&program.graphs);
        let watcher = program.watcher.clone();
        (
            graphs,
            program.loads.clone(),
            program.queues.clone(),
            watcher,
        )
    });
    let Some(graph) = graphs.held_graph(&space, &begun.revision) else {
        return loading(&ctx, &loads, &space, &run, &begun).await;
    };
    let record = record_at_start(&begun.revision, &begun.started, begun.at, &begun.seen);
    let mut carried = Carried {
        ctx: ctx.clone(),
        space,
        run,
        graph,
        revision: begun.revision,
        seen: begun.seen,
        queues,
        watcher,
        state: None,
        made: record.number,
        record,
        steps: 0,
        writing: 0,
        mounts: BTreeMap::new(),
        unanswered: 0,
        open: Open::new(),
    };
    match carried
        .go_on(Occurrence::Started(begun.started), begun.at)
        .await
    {
        Ok(()) => Ok(ended()),
        Err(why) => untaken(&ctx, why).await,
    }
}

/// Returns the program's end, with no value of its own: the record holds how the run ended (Temporal runner §8).
fn ended() -> RawValue {
    raw_of(&json!({}))
}

/// Asks the server to put the graph of `begun`'s revision of `run` in `space` in its map, and fails the program's task, with no command in it: Temporal hands the task again, by then with the graph held.
async fn loading(
    ctx: &WorkflowContext<Program>,
    loads: &UnboundedSender<Load>,
    space: &Space,
    run: &RunId,
    begun: &Begun,
) -> WorkflowResult<RawValue> {
    let load = Load {
        space: space.clone(),
        workflow: begun.seen.workflow.clone(),
        revision: begun.revision.clone(),
    };
    let _ = loads.send(load);
    log::info!(
        "the graph of the run {} of the space {} is being loaded: its program's task fails, and Temporal hands it again",
        run.0,
        space.as_str()
    );
    ctx.force_task_fail(format!(
        "the graph of the revision {} is being loaded",
        begun.revision.as_str()
    ));
    std::future::pending().await
}

/// Says `what` of the run `run` of `space` at `error`, with its space, once for each task in which its program `ctx` comes to it, and not again at a replay.
fn says(ctx: &WorkflowContext<Program>, space: &Space, run: &RunId, what: &str) {
    if !ctx.is_replaying() {
        log::error!("the run {} of the space {} {what}", run.0, space.as_str());
    }
}

/// Fails the program's task, with no command in it, for the reason `why`, which the server says at `error`: Temporal hands the task again, and the run waits for a build that takes it.
async fn untaken(ctx: &WorkflowContext<Program>, why: Untaken) -> WorkflowResult<RawValue> {
    let why = why.says();
    log::error!("the program {} does not go on: {why}", ctx.workflow_id());
    ctx.force_task_fail(why.to_owned());
    std::future::pending().await
}
