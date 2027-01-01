// SPDX-License-Identifier: Apache-2.0
//! What a run's program waits for before it ends: Temporal's answer to each start and to each cancel of a mounted process's program (Temporal runner §6), a refusal of a start among them. Temporal's development server answers both before it hands back the run's last write, so an interceptor of most of these tests, before the library's calls that the program makes, holds each back until after it.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use kinegraph_runner_temporal::RECORD_WRITE;
use kinegraph_runs::record::Status;
use log::Level;
use serde_json::json;
use temporalio_client::WorkflowExecutionStatus;
use temporalio_common::protos::temporal::api::enums::v1::EventType;
use temporalio_sdk::WorkflowCancellationToken;
use temporalio_sdk::workflow_interceptors::{
    CancelExternalWorkflowInput, CancelExternalWorkflowResult, CancellableWorkflowOutboundFuture,
    ScheduleActivityInput, ScheduleActivityResult, StartChildWorkflowInput,
    StartChildWorkflowResult, WorkflowCancellationHandle, WorkflowInterceptor,
    WorkflowInterceptorConstructor, WorkflowInterceptorContext, WorkflowNext,
    WorkflowOutboundFuture,
};

use super::author::{Act, EMISSION, authored};
use super::started::{emission_of, ended_as, program_of, said_to, take_id};
use super::{BEHIND, LIMIT, Node, cancelled, closings, deployed, failures, places, ran};
use crate::history::Behind;
use crate::said::{listen, said_with};
use crate::stored::{Losing, Stored};
use crate::temporal::{carried, carried_over, graphs};

/// The one mounted process of these tests, whose work may take 20 seconds.
const PACK: Node = ("pack", "shop", 20);

/// The timer of the run's program by whose end an answer of Temporal's is held back.
const LATE: Duration = Duration::from_secs(1);

/// Holds back Temporal's answer to the start of a mounted process's program until each write of the record that the run's program asked for is answered, and then until the end of a timer that it asks for by then; and the asking of a cancel until the end of such a timer. So the history holds the last write's answer, the end of the one timer and the end of the other in that order, however long Temporal takes over each.
#[derive(Default)]
struct Late {
    /// How many writes of the record are not answered.
    writing: Rc<Cell<usize>>,
    /// Cancelled once none is, by which the library wakes what waits for it.
    written: WorkflowCancellationToken,
}

impl WorkflowInterceptor for Late {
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
        if input.activity_type() != RECORD_WRITE {
            return next.run(input);
        }
        let (writing, written) = (Rc::clone(&self.writing), self.written.clone());
        writing.set(writing.get() + 1);
        let write = next.run(input);
        let cancellation = write.cancellation_handle();
        let counted = async move {
            let answer = write.await;
            writing.set(writing.get() - 1);
            if writing.get() == 0 {
                written.cancel();
            }
            answer
        };
        CancellableWorkflowOutboundFuture::new(counted, cancellation)
    }

    fn start_child_workflow(
        &self,
        ctx: WorkflowInterceptorContext,
        input: StartChildWorkflowInput,
        next: WorkflowNext<
            'static,
            StartChildWorkflowInput,
            CancellableWorkflowOutboundFuture<StartChildWorkflowResult>,
        >,
    ) -> CancellableWorkflowOutboundFuture<StartChildWorkflowResult> {
        let written = self.written.clone();
        let late = async move {
            let answer = next.run(input).await;
            written.cancelled().await;
            ctx.timer(LATE).await;
            answer
        };
        CancellableWorkflowOutboundFuture::new(late, WorkflowCancellationHandle::new(|_| {}))
    }

    fn cancel_external_workflow(
        &self,
        ctx: WorkflowInterceptorContext,
        input: CancelExternalWorkflowInput,
        next: WorkflowNext<
            'static,
            CancelExternalWorkflowInput,
            WorkflowOutboundFuture<CancelExternalWorkflowResult>,
        >,
    ) -> WorkflowOutboundFuture<CancelExternalWorkflowResult> {
        WorkflowOutboundFuture::new(async move {
            ctx.timer(LATE).await;
            next.run(input).await
        })
    }
}

/// Returns what makes a [`Late`] for each program.
fn late() -> WorkflowInterceptorConstructor {
    WorkflowInterceptorConstructor::new(|_| Late::default())
}

/// A run's program that is to end waits until Temporal has answered the start of a mounted process's program, and until the cancel that follows was asked and answered.
///
/// Scenario: a run whose last work is `pack` is started, with no worker of Temporal's; its program is signalled that `pack` emitted on `packed`, which a program that has not started could not say; the server's worker and the author's then serve, the answer to the start held back until both writes of the record are answered and a timer has then ended, and the asking of the cancel until another has. The program's first step asks for the start, and the step that takes the emission, in the same task, asks the cancel and ends the run.
///
/// Expected behavior:
/// - the run's program asks once that a program be cancelled, that of `pack`;
/// - its history holds, in this order: the answer to the last write of the run's record, the end of the timer that held back the answer to the start, the request to cancel, Temporal's answer to it, and the program's end;
/// - the run completed;
/// - the program of `pack` ended as cancelled.
///
/// It breaks where the run's program ends once its last write is answered, whether the start or the cancel is not: nobody then cancels the program of `pack`, which ends at its limit of time.
#[test]
fn a_run_s_program_ends_once_a_start_is_answered_and_its_cancel_too() {
    carried(LIMIT, |mut rig| async move {
        rig.interceptor = Some(late());
        let document = deployed(&rig, &[PACK]);
        let graphs = graphs();
        let run = (rig.start_by(&document, &json!({}), &graphs, &Behind(BEHIND))).await;
        said_to(&rig, &run, EMISSION, &emission_of(&run)).await;
        let acts = |_: &str| vec![Act::AwaitsCancel, Act::EndsCancelled];
        let program = program_of(&run, "pack");
        let body = authored(&rig, acts, async {
            rig.ended(&run).await;
            ended_as(&rig, &program).await
        });
        let status = rig.serving(&graphs, Box::pin(body)).await;

        let history = rig.history(&run).await;
        assert_eq!(cancelled(&history), [program]);
        let last = |kind: EventType| *places(&history, kind).last().unwrap();
        let order = [
            last(EventType::ActivityTaskCompleted),
            places(&history, EventType::TimerFired)[0],
            last(EventType::RequestCancelExternalWorkflowExecutionInitiated),
            last(EventType::ExternalWorkflowExecutionCancelRequested),
            last(EventType::WorkflowExecutionCompleted),
        ];
        assert!(order.is_sorted(), "{order:?}");
        let record = rig.record(&run).await;
        let status_of_run = &record.run.status;
        assert!(
            matches!(status_of_run, Status::Completed { .. }),
            "{status_of_run:?}"
        );
        assert_eq!(status, WorkflowExecutionStatus::Canceled);
    });
}

/// A run's program whose write is answered as of a run that the store keeps no more as live ends once Temporal has answered the start that it asked for.
///
/// Scenario: a run of `pack`, whose program says nothing, is carried over a store that answers each write of the record as of a run that is not kept, the answer to the start held back until that of its one write is there and a timer has then ended.
///
/// Expected behavior:
/// - the run's program's history holds the end of the timer that holds the answer back, of the two timers that it asked for, and then the program's end;
/// - the program of `pack` is not asked to be cancelled, since nothing of a run that is kept nowhere asks it.
///
/// It breaks where the program ends at the answer to the write.
#[test]
fn a_run_kept_nowhere_ends_once_its_starts_are_answered() {
    carried_over(
        Stored::losing(Losing::EveryRun),
        LIMIT,
        |mut rig| async move {
            rig.interceptor = Some(late());
            let run = ran(&rig, &[PACK], |_| vec![Act::Held], |_| async {}).await;
            let history = rig.history(&run).await;
            let timers = places(&history, EventType::TimerStarted);
            let fired = places(&history, EventType::TimerFired);
            assert_eq!((timers.len(), fired.len()), (2, 1));
            assert_eq!(cancelled(&history), [] as [String; 0]);
        },
    );
}

/// Where Temporal refuses the start of a mounted process's program once the run has ended, the refusal is the answer that the run's program waits for: the server says it, and the program ends.
///
/// Scenario: a run whose last work is `pack` is started, with no worker of Temporal's; a program that is none of the run's is started under the id that the program of `pack` would have, and the run's program is signalled that `pack` emitted on `packed`; the server's worker then serves until the run's program has ended. The program's first step asks for the start, and the step that takes the emission, in the same task, ends the run.
///
/// Expected behavior:
/// - the run's program's history holds that the start failed, no task that failed, and no request to cancel a program, since the one of that id is another's;
/// - the run completed, by `packed`;
/// - of the start the server says one line, at `error`, with the run and its space: that the run takes nothing more, and its program ends, since Temporal refuses the start.
///
/// It breaks where the refusal is what the run's program cannot take, as while the run goes on: each of its tasks then fails, and a run that has ended keeps a program that does not end.
#[test]
fn a_start_refused_once_the_run_has_ended_ends_the_run_s_program() {
    listen();
    carried(LIMIT, |rig| async move {
        let document = deployed(&rig, &[PACK]);
        let graphs = graphs();
        let run = (rig.start_by(&document, &json!({}), &graphs, &Behind(BEHIND))).await;
        take_id(&rig, &program_of(&run, "pack")).await;
        said_to(&rig, &run, EMISSION, &emission_of(&run)).await;
        rig.serving(&graphs, Box::pin(rig.ended(&run))).await;

        let history = rig.history(&run).await;
        let refused = places(&history, EventType::StartChildWorkflowExecutionFailed);
        assert_eq!(refused.len(), 1);
        assert_eq!(failures(&history), []);
        assert_eq!(cancelled(&history), [] as [String; 0]);
        let record = rig.record(&run).await;
        let status_of_run = &record.run.status;
        assert!(
            matches!(status_of_run, Status::Completed { .. }),
            "{status_of_run:?}"
        );
        assert_eq!(
            closings(&record, &[PACK]),
            [("pack", "packed", &json!({"parcel": 1}))]
        );
        let line = format!(
            "the run {} of the space shop takes nothing more, and its program ends: Temporal refuses the start of a mounted process's program",
            run.0
        );
        let said: Vec<(Level, String)> = (said_with(&run.0).into_iter())
            .filter(|(_, line)| line.contains("refuses the start"))
            .collect();
        assert_eq!(said, [(Level::Error, line)]);
    });
}
