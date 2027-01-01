// SPDX-License-Identifier: Apache-2.0
//! What a run's program waits for before it ends: Temporal's answer to each start and to each cancel of a mounted process's program (Temporal runner §6). Temporal's development server answers both before it hands back the run's last write, so an interceptor of these tests, before the library's calls that the program makes, holds each back until after it.

use std::time::Duration;

use graphs::Name;
use kinegraph_runs::record::Status;
use machine::{job_key, root_tag};
use serde_json::json;
use temporalio_client::WorkflowExecutionStatus;
use temporalio_common::protos::temporal::api::enums::v1::EventType;
use temporalio_sdk::workflow_interceptors::{
    CancelExternalWorkflowInput, CancelExternalWorkflowResult, CancellableWorkflowOutboundFuture,
    StartChildWorkflowInput, StartChildWorkflowResult, WorkflowCancellationHandle,
    WorkflowInterceptor, WorkflowInterceptorConstructor, WorkflowInterceptorContext, WorkflowNext,
    WorkflowOutboundFuture,
};

use super::author::{Act, EMISSION, authored};
use super::started::{ended_as, program_of, said_to};
use super::{BEHIND, LIMIT, Node, cancelled, deployed, places, ran};
use crate::history::Behind;
use crate::stored::{Losing, Stored};
use crate::temporal::{carried, carried_over, graphs};

/// The one mounted process of these tests, whose work may take 20 seconds.
const PACK: Node = ("pack", "shop", 20);

/// How long an answer of Temporal's is held back.
const LATE: Duration = Duration::from_secs(1);

/// Holds back, by a timer of the program's, Temporal's answer to the start of a program, and the asking of a program's cancel.
struct Late;

impl WorkflowInterceptor for Late {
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
        let late = async move {
            let answer = next.run(input).await;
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
    WorkflowInterceptorConstructor::new(|_| Late)
}

/// A run's program that is to end waits until Temporal has answered the start of a mounted process's program, and until the cancel that follows was asked and answered.
///
/// Scenario: a run whose last work is `pack` is started, with no worker of Temporal's; its program is signalled that `pack` emitted on `packed`, which a program that has not started could not say; the server's worker and the author's then serve, the answer to the start and the asking of the cancel each held back a second. The program's first step asks for the start, and the step that takes the emission, in the same task, asks the cancel and ends the run.
///
/// Expected behavior:
/// - the run's program's history holds that the program of `pack` started, and, after the last write of the run's record was answered, one request to cancel it, which Temporal carried out before the run's program ended;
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
        let job = job_key(&run, &Name("pack".to_owned()), &root_tag()).0;
        let emission = json!({"job": job, "id": "e1", "port": "packed", "payload": {"parcel": 1}});
        said_to(&rig, &run, EMISSION, &emission).await;
        let acts = |_: &str| vec![Act::AwaitsCancel, Act::EndsCancelled];
        let program = program_of(&run, "pack");
        let body = authored(&rig, acts, async {
            rig.ended(&run).await;
            ended_as(&rig, &program).await
        });
        let status = rig.serving(&graphs, Box::pin(body)).await;

        let history = rig.history(&run).await;
        let last = |kind: EventType| *places(&history, kind).last().unwrap();
        let order = [
            last(EventType::StartChildWorkflowExecutionInitiated),
            last(EventType::ChildWorkflowExecutionStarted),
            last(EventType::ActivityTaskCompleted),
            last(EventType::WorkflowExecutionCompleted),
        ];
        assert!(order.is_sorted(), "{order:?}");
        assert_eq!(cancelled(&history), [program]);
        let asked = last(EventType::RequestCancelExternalWorkflowExecutionInitiated);
        let answered = last(EventType::ExternalWorkflowExecutionCancelRequested);
        assert!(order[2] < asked && asked < answered, "{order:?} {asked}");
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
/// Scenario: a run of `pack`, whose program says nothing, is carried over a store that answers each write of the record as of a run that is not kept, the answer to the start held back a second.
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
