// SPDX-License-Identifier: Apache-2.0
//! What becomes of a message that comes as its run's program ends (Temporal runner §8): the program answers each that it took before it ends, whether its run ended, or the store keeps the run no more, or never kept it; and a message of a program that Temporal ended, by force or by its limit of time, is answered as one of a run that has ended.

use std::cell::Cell;
use std::time::Duration;

use futures_util::future::join;
use kinegraph_runner::Runner;
use kinegraph_runner_temporal::{PROGRAM, ProgramId, RECORD_WRITE, START_READ, raw};
use kinegraph_runs::{MessageReply, RunId};
use log::Level;
use serde_json::{Value, json};
use temporalio_client::{WorkflowStartOptions, WorkflowTerminateOptions};
use temporalio_common::UntypedWorkflow;
use temporalio_common::protos::temporal::api::enums::v1::EventType;
use temporalio_sdk::WorkflowCancellationToken;
use temporalio_sdk::workflow_interceptors::{
    CancellableWorkflowOutboundFuture, HandleUpdateInput, HandleUpdateResult,
    ScheduleActivityInput, ScheduleActivityResult, WorkflowInterceptor,
    WorkflowInterceptorConstructor, WorkflowInterceptorContext, WorkflowInterceptorFuture,
    WorkflowNext,
};
use tokio::time::Instant;

use super::{
    AN_HOUR, LIMIT, Until, message, nudged, said_of_messages, sent, until_handed, updates,
};
use crate::carried::mounted::{failures, places, seen};
use crate::driver::updated;
use crate::history::{BEHIND, Behind};
use crate::limits::begins;
use crate::said::listen;
use crate::stored::{Losing, Stored};
use crate::temporal::{Rig, carried, carried_over, graphs};
use crate::{run, shop};

/// How long after the end of its program a message's sender has its answer at the latest: less than half of the minute for which the runner waits for one.
const SOON: Duration = Duration::from_secs(25);

/// Returns the answer of each update that the history of the program of `run` holds, where it stands before the program's own end, and fails where the program did not end by its end.
async fn answered_before_the_end(rig: &Rig, run: &RunId) -> Vec<Result<Value, String>> {
    let history = rig.history(run).await;
    let ended = places(&history, EventType::WorkflowExecutionCompleted);
    assert_eq!(ended.len(), 1, "the program did not end by its end");
    assert_eq!(failures(&history), []);
    let answers = updates(&history).into_iter().map(|update| {
        let (at, answer) = (update.answer).expect("the program ended with a message unanswered");
        assert!(at < ended[0], "the program's end stands before an answer");
        answer
    });
    answers.collect()
}

/// A run's program that has ended its run answers each message that comes before its own end, and ends once the last is answered, though nothing else of it is at work by then; and a message that comes later is answered alike.
///
/// Scenario: a run whose one wait is over at once is carried to its end, with the answers to the writes of its record held back from its program until it is handed two updates; once the write of its last step is made, its program is handed an update whose argument is the text `unspoken`, and then, through the runner, the message `m1`, with which the answers to the writes come; and once the program has ended, the runner hands the run the message `m2`.
///
/// Expected behavior:
/// - the first update is answered `null`, and the server says at `error` that it cannot be read, as it does while a run is open;
/// - `m1` and `m2` are each answered `run_ended`;
/// - the program's history holds both updates with their answers, before the program's end, and nothing of `m2`;
/// - the record holds no message.
///
/// It breaks where the program ends once its last write is answered, with an update open, which Temporal then answers for it; and where it drops what comes once its run has ended.
#[test]
fn a_program_ends_once_each_message_that_it_took_is_answered() {
    listen();
    carried(LIMIT, |mut rig| async move {
        rig.interceptor = Some(until_handed(2, RECORD_WRITE));
        let document = nudged(&rig, 1);
        let graphs = graphs();
        let body = async {
            let run = (rig.start_by(&document, &json!({}), &graphs, &Behind(BEHIND))).await;
            rig.store.made(3).await;
            let unread = raw(&json!("unspoken")).unwrap();
            let answer = sent(&rig, &run, "u0", unread).await.await.unwrap();
            assert_eq!(answer, Ok(Value::Null));
            let m1 = message("m1", &json!("o1"));
            let reply = rig.runner().message(&shop(), &run, m1).await;
            assert_eq!(reply, Ok(MessageReply::RunEnded));
            rig.ended(&run).await;
            let m2 = message("m2", &json!("o2"));
            let reply = rig.runner().message(&shop(), &run, m2).await;
            assert_eq!(reply, Ok(MessageReply::RunEnded));
            run
        };
        let run = rig.serving(&graphs, Box::pin(body)).await;
        let answers = answered_before_the_end(&rig, &run).await;
        assert_eq!(
            answers,
            [Ok(Value::Null), Ok(json!({"verdict": "run_ended"}))]
        );
        let record = rig.record(&run).await;
        assert!(record.run.status.has_ended());
        assert_eq!(record.messages, []);
        let line = format!(
            "the run {} of the space shop takes nothing of an update `kinegraph.message`: it cannot be read",
            run.0
        );
        assert_eq!(said_of_messages(&run), [(Level::Error, line)]);
    });
}

/// The program of a run that the store keeps no more as live, which ends at the answer to its write, answers the message that came with that answer before it ends.
///
/// Scenario: a run that waits an hour is carried over a store that answers each write of the record as of a run that is not kept, its answer held back from the program until it is handed a message; once the store has answered, the runner hands the run the message `m1`.
///
/// Expected behavior:
/// - `m1` is answered `admitted`, as the machine judged it before the program took the answer to the write;
/// - the program ends, and its history holds the message's answer before its end.
///
/// It breaks where the program ends at the answer to the write, with the message's update open.
#[test]
fn a_program_of_a_run_that_is_kept_nowhere_answers_its_message_before_it_ends() {
    let store = Stored::losing(Losing::EveryRun);
    carried_over(store, LIMIT, |mut rig| async move {
        rig.interceptor = Some(until_handed(1, RECORD_WRITE));
        let document = nudged(&rig, AN_HOUR);
        let graphs = graphs();
        let body = async {
            let run = rig.start_of(&document, &json!({}), &graphs).await;
            let _ = seen(&rig, &run, EventType::ActivityTaskCompleted, 2).await;
            let m1 = message("m1", &json!("o1"));
            let reply = rig.runner().message(&shop(), &run, m1).await;
            assert_eq!(reply, Ok(MessageReply::Admitted));
            rig.ended(&run).await;
            run
        };
        let run = rig.serving(&graphs, Box::pin(body)).await;
        let answers = answered_before_the_end(&rig, &run).await;
        assert_eq!(answers, [Ok(json!({"verdict": "admitted"}))]);
    });
}

/// The program of a run that the store keeps no more as live ends with its last answer, though that is of a message that asks for no write, and the timer of its run is open.
///
/// Scenario: a run that waits an hour is carried over a store that answers each write of the record as of a run that is not kept, its answer held back from the program until it is handed a message; once the store has answered, the program is handed an update whose argument is the text `unspoken`.
///
/// Expected behavior:
/// - the update is answered `null`;
/// - the program ends, with the hour's wait before it, and its history holds the answer before its end, and no write that it asked for after the first.
///
/// It breaks where the program, once it has given its last answer, waits for what is open.
#[test]
fn a_program_of_a_run_that_is_kept_nowhere_ends_with_its_last_answer() {
    let store = Stored::losing(Losing::EveryRun);
    carried_over(store, LIMIT, |mut rig| async move {
        rig.interceptor = Some(until_handed(1, RECORD_WRITE));
        let document = nudged(&rig, AN_HOUR);
        let graphs = graphs();
        let body = async {
            let run = rig.start_of(&document, &json!({}), &graphs).await;
            let _ = seen(&rig, &run, EventType::ActivityTaskCompleted, 2).await;
            let unread = raw(&json!("unspoken")).unwrap();
            let answer = sent(&rig, &run, "u0", unread).await.await.unwrap();
            assert_eq!(answer, Ok(Value::Null));
            rig.ended(&run).await;
            run
        };
        let run = rig.serving(&graphs, Box::pin(body)).await;
        let answers = answered_before_the_end(&rig, &run).await;
        assert_eq!(answers, [Ok(Value::Null)]);
        let history = rig.history(&run).await;
        let asked = places(&history, EventType::ActivityTaskScheduled);
        assert_eq!(asked.len(), 2, "the reading of the start and one write");
    });
}

/// Holds back the answer to each write of the record until the program was handed a message, and the answer that the program gives to that message until it was handed another.
struct OneThenAnother {
    /// Holds back the answers to the writes.
    writes: Until,
    /// Whether the program was handed a message.
    begun: Cell<bool>,
    /// Cancelled once the program was handed another, by which the library wakes what waits for it.
    another: WorkflowCancellationToken,
}

impl WorkflowInterceptor for OneThenAnother {
    fn handle_update<'a>(
        &'a self,
        ctx: WorkflowInterceptorContext,
        input: HandleUpdateInput,
        next: WorkflowNext<
            'a,
            HandleUpdateInput,
            WorkflowInterceptorFuture<'a, HandleUpdateResult>,
        >,
    ) -> WorkflowInterceptorFuture<'a, HandleUpdateResult> {
        let answered = self.writes.handle_update(ctx, input, next);
        if self.begun.replace(true) {
            self.another.cancel();
            return answered;
        }
        WorkflowInterceptorFuture::new(async move {
            let answer = answered.await;
            self.another.cancelled().await;
            answer
        })
    }

    fn schedule_activity(
        &self,
        ctx: WorkflowInterceptorContext,
        input: ScheduleActivityInput,
        next: WorkflowNext<
            'static,
            ScheduleActivityInput,
            CancellableWorkflowOutboundFuture<ScheduleActivityResult>,
        >,
    ) -> CancellableWorkflowOutboundFuture<ScheduleActivityResult> {
        self.writes.schedule_activity(ctx, input, next)
    }
}

/// A message that comes once the program was told that the store keeps its run no more as live, as the program waits for the answer to another alone, is answered as one of a run that has ended, and the program ends with that answer, though the timer of its run is open.
///
/// Scenario: a run that waits an hour is carried over a store that answers each write of the record as of a run that is not kept; its program is handed an update whose argument is the text `unspoken`, with which the store's answer comes, and whose own answer is held back until the program is handed another; once the history holds that the program took it, the runner hands the run the message `m1`.
///
/// Expected behavior:
/// - the update is answered `null`, and `m1` `run_ended`;
/// - the program ends, with the hour's wait before it, and its history holds both answers before its end.
///
/// It breaks where the program, once it has given its last answer, waits for what is open.
#[test]
fn a_message_of_a_run_that_is_kept_nowhere_is_answered_as_its_program_ends() {
    let store = Stored::losing(Losing::EveryRun);
    carried_over(store, LIMIT, |mut rig| async move {
        rig.interceptor = Some(WorkflowInterceptorConstructor::new(|_| OneThenAnother {
            writes: Until::of(1, RECORD_WRITE),
            begun: Cell::new(false),
            another: WorkflowCancellationToken::new(),
        }));
        let document = nudged(&rig, AN_HOUR);
        let graphs = graphs();
        let body = async {
            let run = rig.start_of(&document, &json!({}), &graphs).await;
            let _ = seen(&rig, &run, EventType::ActivityTaskCompleted, 2).await;
            let unread = raw(&json!("unspoken")).unwrap();
            let first = sent(&rig, &run, "u0", unread).await;
            updated(&rig, &run).await;
            let m1 = message("m1", &json!("o1"));
            let reply = rig.runner().message(&shop(), &run, m1).await;
            assert_eq!(reply, Ok(MessageReply::RunEnded));
            assert_eq!(first.await.unwrap(), Ok(Value::Null));
            rig.ended(&run).await;
            run
        };
        let run = rig.serving(&graphs, Box::pin(body)).await;
        let answers = answered_before_the_end(&rig, &run).await;
        assert_eq!(
            answers,
            [Ok(Value::Null), Ok(json!({"verdict": "run_ended"}))]
        );
    });
}

/// A program whose run's start the store does not keep, which carries no run, answers the message that came before its end as one of a run that has ended.
///
/// Scenario: the runner starts the program of a run that the store does not keep, the answer to its reading of the start held back from it until it is handed a message, and hands that run the message `m1`.
///
/// Expected behavior:
/// - `m1` is answered `run_ended`;
/// - the program ends, and its history holds the message's answer before its end.
///
/// It breaks where the program ends at the answer to the reading, with the message's update open.
#[test]
fn a_program_with_no_start_to_read_answers_its_message_before_it_ends() {
    carried(LIMIT, |mut rig| async move {
        rig.interceptor = Some(until_handed(1, START_READ));
        let body = async {
            rig.runner().carry_out(&shop(), &run()).await.unwrap();
            let m1 = message("m1", &json!("o1"));
            let reply = rig.runner().message(&shop(), &run(), m1).await;
            assert_eq!(reply, Ok(MessageReply::RunEnded));
            rig.ended(&run()).await;
        };
        rig.serving(&graphs(), Box::pin(body)).await;
        let answers = answered_before_the_end(&rig, &run()).await;
        assert_eq!(answers, [Ok(json!({"verdict": "run_ended"}))]);
    });
}

/// A program whose run's start the store does not keep answers the message that came before its end though Temporal was asked to cancel it.
///
/// Scenario: the runner starts the program of a run that the store does not keep, the answer to its reading of the start held back from it until it is handed a message; Temporal is asked to cancel the program, and the runner then hands that run the message `m1`.
///
/// Expected behavior:
/// - `m1` is answered `run_ended`;
/// - the program ends by its own end, and its history holds the request, and then the message's answer, before that end.
///
/// It breaks where the request ends the program's wait for the answer to its message's update.
#[test]
fn a_cancelled_program_with_no_start_to_read_answers_its_message_before_it_ends() {
    carried(LIMIT, |mut rig| async move {
        rig.interceptor = Some(until_handed(1, START_READ));
        let body = async {
            rig.runner().carry_out(&shop(), &run()).await.unwrap();
            rig.cancel(&run()).await;
            let m1 = message("m1", &json!("o1"));
            let reply = rig.runner().message(&shop(), &run(), m1).await;
            assert_eq!(reply, Ok(MessageReply::RunEnded));
            rig.ended(&run()).await;
        };
        rig.serving(&graphs(), Box::pin(body)).await;
        let answers = answered_before_the_end(&rig, &run()).await;
        assert_eq!(answers, [Ok(json!({"verdict": "run_ended"}))]);
        let history = rig.history(&run()).await;
        let requested = places(&history, EventType::WorkflowExecutionCancelRequested);
        assert_eq!(requested.len(), 1);
        assert!(requested[0] < updates(&history)[0].taken_at);
    });
}

/// Holds back the answer that a run's program gives to each message, for an hour.
struct Silent;

impl WorkflowInterceptor for Silent {
    fn handle_update<'a>(
        &'a self,
        ctx: WorkflowInterceptorContext,
        input: HandleUpdateInput,
        next: WorkflowNext<
            'a,
            HandleUpdateInput,
            WorkflowInterceptorFuture<'a, HandleUpdateResult>,
        >,
    ) -> WorkflowInterceptorFuture<'a, HandleUpdateResult> {
        WorkflowInterceptorFuture::new(async move {
            let answer = next.run(input).await;
            ctx.timer(Duration::from_secs(AN_HOUR)).await;
            answer
        })
    }
}

/// The sender of a message that a program took and did not answer is told that the run has ended, soon after Temporal ended the program by force.
///
/// Scenario: the runner hands a run that waits an hour the message `m1`, whose answer is held back; once the program's history holds the message's update, Temporal is asked to end the program by force.
///
/// Expected behavior:
/// - the runner answers `run_ended`, within 25 seconds of the program's end.
///
/// It breaks where what Temporal says of such an update is taken as a message that was not served.
#[test]
fn a_message_open_as_its_program_is_ended_by_force_is_answered_as_run_ended() {
    carried(LIMIT, |mut rig| async move {
        rig.interceptor = Some(WorkflowInterceptorConstructor::new(|_| Silent));
        let document = nudged(&rig, AN_HOUR);
        let graphs = graphs();
        let body = async {
            let run = rig.start_of(&document, &json!({}), &graphs).await;
            let m1 = message("m1", &json!("o1"));
            let runner = rig.runner();
            let space = shop();
            let forced = async {
                begins("the wait for a message that the program took");
                while updates(&rig.history(&run).await).is_empty() {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
                let id = ProgramId::of(&shop(), &run).as_str().to_owned();
                let program = rig.client.get_workflow_handle::<UntypedWorkflow>(id);
                let options = WorkflowTerminateOptions::default();
                program.terminate(options).await.unwrap();
                begins("the answer of a message whose program was ended");
                Instant::now()
            };
            let handing = async {
                let reply = runner.message(&space, &run, m1).await;
                (reply, Instant::now())
            };
            let ((reply, answered), ended) = join(handing, forced).await;
            assert_eq!(reply, Ok(MessageReply::RunEnded));
            let took = answered.saturating_duration_since(ended);
            assert!(took < SOON, "{took:?}");
        };
        rig.serving(&graphs, Box::pin(body)).await;
    });
}

/// The sender of a message that no worker was handed is told that the run has ended, soon after Temporal ended the program at its limit of time.
///
/// Scenario: a run's program is started with a limit of 5 seconds from its start to its end, with no worker of Temporal's, and the runner hands the run the message `m1`.
///
/// Expected behavior:
/// - the runner answers `run_ended`, within 30 seconds of the program's start.
///
/// It breaks where what Temporal says of such an update is taken as a message that was not served.
#[test]
fn a_message_open_as_its_program_passes_its_limit_is_answered_as_run_ended() {
    carried(LIMIT, |rig| async move {
        let limit = Duration::from_secs(5);
        let id = ProgramId::of(&shop(), &run()).as_str().to_owned();
        let options = WorkflowStartOptions::new("kinegraph".to_owned(), id);
        let started = Instant::now();
        (rig.client)
            .start_workflow(
                UntypedWorkflow::new(PROGRAM),
                raw(&json!({"space": "shop", "run": run().0})).unwrap(),
                options.execution_timeout(limit).build(),
            )
            .await
            .unwrap();
        begins("the answer of a message whose program is to pass its limit");
        let m1 = message("m1", &json!("o1"));
        let reply = rig.runner().message(&shop(), &run(), m1).await;
        assert_eq!(reply, Ok(MessageReply::RunEnded));
        let took = started.elapsed();
        assert!(took >= limit && took < limit + SOON, "{took:?}");
    });
}
