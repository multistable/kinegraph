// SPDX-License-Identifier: Apache-2.0
//! What a run's program does with a message, which the Temporal runner hands it as an update of Temporal's (Temporal runner §3): what it answers, and that it goes on (`answers.rs`), in which place it takes one of the signals, the timers and the writes of its task, and over another worker too (`order.rs`), what it answers before it ends (`ending.rs`), and what the runner answers where no program does (`unserved.rs`).

mod answers;
mod ending;
mod order;
mod unserved;

use std::cell::Cell;
use std::time::Duration;

use graphs::Name;
use kinegraph_runner_temporal::{ProgramId, raw};
use kinegraph_runs::{ArrivalId, Message, MessageFor, RunId, Sender};
use log::Level;
use serde_json::{Value, json};
use temporalio_client::errors::WorkflowUpdateError;
use temporalio_client::tonic::{Code, Request};
use temporalio_client::{Client, UntypedUpdate, WorkflowExecuteUpdateOptions};
use temporalio_common::UntypedWorkflow;
use temporalio_common::data_converters::RawValue;
use temporalio_common::protos::temporal::api::common::v1::{Payload, Payloads, WorkflowExecution};
use temporalio_common::protos::temporal::api::history::v1::HistoryEvent;
use temporalio_common::protos::temporal::api::history::v1::history_event::Attributes;
use temporalio_common::protos::temporal::api::update::v1::{UpdateRef, outcome};
use temporalio_common::protos::temporal::api::workflowservice::v1::PollWorkflowExecutionUpdateRequest;
use temporalio_sdk::WorkflowCancellationToken;
use temporalio_sdk::workflow_interceptors::{
    CancellableWorkflowOutboundFuture, HandleUpdateInput, HandleUpdateResult,
    ScheduleActivityInput, ScheduleActivityResult, WorkflowInterceptor,
    WorkflowInterceptorConstructor, WorkflowInterceptorContext, WorkflowInterceptorFuture,
    WorkflowNext,
};
use tokio::task::JoinHandle;

use crate::dev_server::NAMESPACE;
use crate::kept_texts::kept;
use crate::limits::begins;
use crate::said::said_with;
use crate::shop;
use crate::temporal::Rig;

/// The time within which a test's run ends.
const LIMIT: Duration = Duration::from_secs(60);

/// The name of the update that hands a run's program a message.
const MESSAGE: &str = "kinegraph.message";

/// The seconds of an hour, for which the wait of a test's workflow keeps its run open.
const AN_HOUR: u64 = 3600;

/// Deploys to `shop` the workflow `nudged`, and returns its document: a start; the wait `hold` of `seconds` after it, which keeps the run open; and the receive `asked`, named `nudge`, of messages that hold a text `order`, with the transform `noted` after it.
fn nudged(rig: &Rig, seconds: u64) -> String {
    let document = json!({
        "kinegraph": 1,
        "name": "nudged",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "hold", "kind": "wait@1", "with": {"duration_seconds": seconds}},
            {"id": "asked", "kind": "receive@1", "with": {
                "name": "nudge",
                "data_schema": {
                    "type": "object", "properties": {"order": {"type": "string"}}, "required": ["order"],
                },
            }},
            {"id": "noted", "kind": "transform@1", "with": {"value": {"$expr": "steps.asked.output.order"}}}
        ],
        "edges": [{"from": "start", "to": "hold"}, {"from": "asked", "to": "noted"}],
        "output": {"done": true},
    })
    .to_string();
    (rig.deployments).deploy(&shop(), &[kept("nudged", &document, &[])]);
    document
}

/// Returns the message `id` for the receive `nudge`, which holds `order` as its order, from the principal `ana`.
fn message(id: &str, order: &Value) -> Message {
    Message {
        id: ArrivalId(id.to_owned()),
        r#for: MessageFor::Receive(Name("nudge".to_owned())),
        payload: json!({"order": order}),
        sender: Sender::Principal("ana".to_owned()),
    }
}

/// Returns `message` as the argument of the update that hands it to a program.
fn given(message: &Message) -> RawValue {
    raw(&serde_json::to_value(message).unwrap()).unwrap()
}

/// Sends the program of `run` the update `kinegraph.message` under the id `update`, with the argument `given`, through the rig's client, and waits until Temporal holds it. Returns what waits for its answer, which is the value that the program answers, or the message of the failure with which the update failed.
async fn sent(
    rig: &Rig,
    run: &RunId,
    update: &str,
    given: RawValue,
) -> JoinHandle<Result<Value, String>> {
    let caller = tokio::spawn(answer(
        rig.client.clone(),
        run.clone(),
        update.to_owned(),
        given,
    ));
    held(rig, run, update).await;
    caller
}

/// Sends the update that [`sent`] sends, and returns its answer.
async fn answer(
    client: Client,
    run: RunId,
    update: String,
    given: RawValue,
) -> Result<Value, String> {
    let id = ProgramId::of(&shop(), &run).as_str().to_owned();
    let program = client.get_workflow_handle::<UntypedWorkflow>(id);
    let options = WorkflowExecuteUpdateOptions::builder().update_id(update);
    let message = UntypedUpdate::<UntypedWorkflow>::new(MESSAGE);
    let answered = program.execute_update(message, given, options.build());
    match answered.await {
        Ok(answer) => Ok(value_of(&answer.payloads)),
        Err(WorkflowUpdateError::Failed(failure)) => Err(failure.message),
        Err(why) => panic!("the update was neither answered nor failed: {why:?}"),
    }
}

/// Waits until Temporal holds the update `update` of the program of `run`, whether a worker was handed it or not.
async fn held(rig: &Rig, run: &RunId, update: &str) {
    begins("the wait for an update that Temporal holds");
    let execution = WorkflowExecution {
        workflow_id: ProgramId::of(&shop(), run).as_str().to_owned(),
        run_id: String::new(),
    };
    let asked = PollWorkflowExecutionUpdateRequest {
        namespace: NAMESPACE.to_owned(),
        update_ref: Some(UpdateRef {
            workflow_execution: Some(execution),
            update_id: update.to_owned(),
        }),
        ..PollWorkflowExecutionUpdateRequest::default()
    };
    let mut service = rig.client.connection().workflow_service();
    loop {
        let found = service.poll_workflow_execution_update(Request::new(asked.clone()));
        match found.await {
            Ok(_) => return,
            Err(status) => assert_eq!(status.code(), Code::NotFound, "{status:?}"),
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// An update that a program's history holds.
#[derive(Debug)]
struct Update {
    /// The id that whoever sent it gave it.
    id: String,
    /// The text of its one argument.
    argument: String,
    /// Where the history holds that the program took it.
    taken_at: usize,
    /// Where the history holds its answer, with the value of it or its failure's message, where it was answered.
    answer: Option<(usize, Result<Value, String>)>,
}

/// Returns each update of `history`, which are each of the name `kinegraph.message`, in the order in which the program took them.
fn updates(history: &[HistoryEvent]) -> Vec<Update> {
    let mut updates: Vec<Update> = Vec::new();
    for (at, event) in history.iter().enumerate() {
        match &event.attributes {
            Some(Attributes::WorkflowExecutionUpdateAcceptedEventAttributes(taken)) => {
                let request = taken.accepted_request.as_ref().unwrap();
                let input = request.input.as_ref().unwrap();
                assert_eq!(input.name, MESSAGE);
                let payloads = &input.args.as_ref().unwrap().payloads;
                updates.push(Update {
                    id: request.meta.as_ref().unwrap().update_id.clone(),
                    argument: String::from_utf8(payloads[0].data.clone()).unwrap(),
                    taken_at: at,
                    answer: None,
                });
            }
            Some(Attributes::WorkflowExecutionUpdateCompletedEventAttributes(answered)) => {
                let id = &answered.meta.as_ref().unwrap().update_id;
                let update = updates.iter_mut().find(|update| update.id == *id).unwrap();
                let outcome = answered.outcome.as_ref().unwrap().value.as_ref().unwrap();
                let answer = match outcome {
                    outcome::Value::Success(Payloads { payloads }) => Ok(value_of(payloads)),
                    outcome::Value::Failure(failure) => Err(failure.message.clone()),
                };
                update.answer = Some((at, answer));
            }
            _ => {}
        }
    }
    updates
}

/// Returns the value that `payloads`, which hold one, write.
fn value_of(payloads: &[Payload]) -> Value {
    let [payload] = payloads else {
        panic!("not one value: {payloads:?}");
    };
    serde_json::from_slice(&payload.data).unwrap()
}

/// Returns each line said of a message for `run`, or of an update of its program's, with its level, in their order.
fn said_of_messages(run: &RunId) -> Vec<(Level, String)> {
    (said_with(&run.0).into_iter())
        .filter(|(_, line)| line.contains("a message") || line.contains("an update"))
        .collect()
}

/// Holds back what Temporal answers a run's program until the program was handed as many messages as it counts, so that the last of them and the answers are both there as the program goes on, however long Temporal takes over each.
struct Until {
    /// The type of the activities whose answers it holds back.
    of: &'static str,
    /// How many messages the program is to be handed before.
    left: Cell<usize>,
    /// Cancelled once it was handed them, by which the library wakes what waits for it.
    handed: WorkflowCancellationToken,
}

/// Returns what makes an [`Until`] for each program, which holds back the answer to each activity of the type `of` until `messages` messages were handed.
fn until_handed(messages: usize, of: &'static str) -> WorkflowInterceptorConstructor {
    WorkflowInterceptorConstructor::new(move |_| Until::of(messages, of))
}

impl Until {
    /// Returns one that holds back the answer to each activity of the type `of` until `messages` messages were handed.
    fn of(messages: usize, of: &'static str) -> Self {
        Self {
            of,
            left: Cell::new(messages),
            handed: WorkflowCancellationToken::new(),
        }
    }
}

impl WorkflowInterceptor for Until {
    fn handle_update<'a>(
        &'a self,
        _ctx: WorkflowInterceptorContext,
        input: HandleUpdateInput,
        next: WorkflowNext<
            'a,
            HandleUpdateInput,
            WorkflowInterceptorFuture<'a, HandleUpdateResult>,
        >,
    ) -> WorkflowInterceptorFuture<'a, HandleUpdateResult> {
        self.left.set(self.left.get().saturating_sub(1));
        if self.left.get() == 0 {
            self.handed.cancel();
        }
        next.run(input)
    }

    fn schedule_activity(
        &self,
        _ctx: WorkflowInterceptorContext,
        input: ScheduleActivityInput,
        next: WorkflowNext<
            'static,
            ScheduleActivityInput,
            CancellableWorkflowOutboundFuture<ScheduleActivityResult>,
        >,
    ) -> CancellableWorkflowOutboundFuture<ScheduleActivityResult> {
        let held = self.of == input.activity_type();
        let asked = next.run(input);
        if !held {
            return asked;
        }
        let handed = self.handed.clone();
        let cancellation = asked.cancellation_handle();
        let late = async move {
            let answer = asked.await;
            handed.cancelled().await;
            answer
        };
        CancellableWorkflowOutboundFuture::new(late, cancellation)
    }
}
