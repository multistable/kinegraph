// SPDX-License-Identifier: Apache-2.0
//! How the program of a mounted process is started, and how its deadline and a cancel end it (Temporal runner §6), read from the history of its run's program, which is exact, and from what Temporal says of the program.

use std::time::Duration;

use graphs::Name;
use kinegraph_runner_temporal::{ProgramId, raw};
use kinegraph_runs::RunId;
use log::Level;
use machine::{job_key, root_tag};
use serde_json::{Value, json};
use temporalio_client::{
    UntypedSignal, WorkflowDescribeOptions, WorkflowExecutionStatus, WorkflowSignalOptions,
    WorkflowStartOptions,
};
use temporalio_common::UntypedWorkflow;
use temporalio_common::protos::temporal::api::enums::v1::{
    EventType, ParentClosePolicy, WorkflowIdReusePolicy,
};

use super::author::{Act, emits, let_go};
use super::{
    BEHIND, LIMIT, Node, cancelled, closings, deployed, failures, places, ran, seen, starts, timers,
};
use crate::history::Behind;
use crate::limits::begins;
use crate::said::{listen, said_with};
use crate::shop;
use crate::temporal::{Rig, carried, graphs};

/// The one mounted process of most of these tests, whose work may take 20 seconds.
const PACK: Node = ("pack", "shop", 20);

/// Returns the id of the program of the job of `node` in `run`, as Temporal runner §6 writes it: the run's program's id, `/`, and the SHA-256 of the job's key.
pub(super) fn program_of(run: &RunId, node: &str) -> String {
    let job = job_key(run, &Name(node.to_owned()), &root_tag());
    format!("shop/{}/{}", run.0, kinegraph_runs::hashed(&job.0))
}

/// Returns the emission on `packed` of the work of `pack` in `run`.
pub(super) fn emission_of(run: &RunId) -> Value {
    let job = job_key(run, &Name("pack".to_owned()), &root_tag()).0;
    json!({"job": job, "id": "e1", "port": "packed", "payload": {"parcel": 1}})
}

/// Returns how Temporal says that the program of the id `program` stands, once it has ended.
pub(super) async fn ended_as(rig: &Rig, program: &str) -> WorkflowExecutionStatus {
    begins("the wait for the end of a mounted process's program");
    let program = (rig.client).get_workflow_handle::<UntypedWorkflow>(program.to_owned());
    loop {
        let described = (program.describe(WorkflowDescribeOptions::default()))
            .await
            .unwrap();
        if described.status() != WorkflowExecutionStatus::Running {
            return described.status();
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// The program of a mounted process is started as Temporal runner §6 says.
///
/// Scenario: a run of `pack`, of the mounted process `shop.pack@1`, whose work may take 20 seconds, is carried to its end, its program emitting on `packed`; its program's history is read.
///
/// Expected behavior:
/// - the history holds one start of a program, of the type `shop.pack@1`, on the queue `shop`, under the id of the run's program, `/` and the SHA-256 of the job's key;
/// - its limit of time from its start to its last end is 20 seconds;
/// - Temporal leaves it alone when the run's program ends, and refuses a second one of its id, live or ended;
/// - its one argument, in its canonical form, holds `given`, `key`, `kind`, `node`, `run`, `secrets`, `space`, `tag`, `trace` and `version`, each as a worker is handed it, and no other member: neither `attempt` nor `deadline`, and no `connection`, since the kind takes none.
#[test]
fn a_mounted_process_s_program_is_started_as_its_page_says() {
    carried(LIMIT, |rig| async move {
        let run = ran(&rig, &[PACK], |_| vec![emits("e1", 1)], |_| async {}).await;
        let history = rig.history(&run).await;
        let starts = starts(&history);
        let [start] = starts[..] else {
            panic!("not one start: {starts:?}");
        };
        assert_eq!(start.workflow_type.as_ref().unwrap().name, "shop.pack@1");
        assert_eq!(start.task_queue.as_ref().unwrap().name, "shop");
        assert_eq!(start.workflow_id, program_of(&run, "pack"));
        let limit = start.workflow_execution_timeout.unwrap();
        assert_eq!((limit.seconds, limit.nanos), (20, 0));
        assert_eq!(start.parent_close_policy(), ParentClosePolicy::Abandon);
        let reuse = start.workflow_id_reuse_policy();
        assert_eq!(reuse, WorkflowIdReusePolicy::RejectDuplicate);

        let payloads = &start.input.as_ref().unwrap().payloads;
        let [argument] = &payloads[..] else {
            panic!("not one argument: {payloads:?}");
        };
        assert_eq!(argument.metadata["encoding"], b"json/plain");
        let text = std::str::from_utf8(&argument.data).unwrap();
        let read: Value = serde_json::from_str(text).unwrap();
        let trace = read["trace"].as_str().unwrap();
        assert!(trace.len() == 55 && trace.starts_with("00-"), "{trace}");
        let expected = json!({
            "given": {"config": {"order_id": "o1"}},
            "key": job_key(&run, &Name("pack".to_owned()), &root_tag()).0,
            "kind": "shop.pack",
            "node": "pack",
            "run": run.0,
            "secrets": [],
            "space": "shop",
            "tag": root_tag().0,
            "trace": trace,
            "version": "1",
        });
        assert_eq!(text, expected.to_string());
    });
}

/// The longest that Temporal's development server lets a timer or a program last, in seconds: a hundred years of 365 days.
const A_HUNDRED_YEARS: i64 = 100 * 365 * 24 * 60 * 60;

/// The longest time that a kind may state, 4,294,967,295 seconds, is taken: Temporal's server cuts the length of the deadline's timer and its limit on the program to a hundred years each, so that both are of one length, and refuses neither.
///
/// Scenario: a run of `pack`, whose work may take 4,294,967,295 seconds, is carried to its end, its program emitting on `packed`.
///
/// Expected behavior:
/// - the run's program's history holds one timer and one start, the length of the one and the limit of time of the other a hundred years;
/// - no task of the run's program failed, and `pack` closed on `packed`.
#[test]
fn the_longest_limit_of_time_is_taken_as_a_hundred_years() {
    carried(LIMIT, |rig| async move {
        let nodes = [("pack", "shop", u32::MAX)];
        let run = ran(&rig, &nodes, |_| vec![emits("e1", 1)], |_| async {}).await;
        let history = rig.history(&run).await;
        assert_eq!(timers(&history), [A_HUNDRED_YEARS]);
        let limits: Vec<i64> = (starts(&history).iter())
            .map(|start| start.workflow_execution_timeout.unwrap().seconds)
            .collect();
        assert_eq!(limits, [A_HUNDRED_YEARS]);
        assert_eq!(failures(&history), []);
        let record = rig.record(&run).await;
        assert_eq!(
            closings(&record, &nodes),
            [("pack", "packed", &json!({"parcel": 1}))]
        );
    });
}

/// A process that closes by an emission is cancelled once, by its program's id, and the timer of its deadline with it.
///
/// Scenario: a run of `pack` is carried to its end; its program emits on `packed`, waits until Temporal asks that it be cancelled, and ends as cancelled.
///
/// Expected behavior:
/// - the run's program's history holds one request to cancel a program, of the mounted process's, and the end of the deadline's timer as cancelled;
/// - the program of the mounted process ended as cancelled.
///
/// It breaks where the cancel is not asked, or is asked of another id: the program then ends at its limit of time; and where the timer is left.
#[test]
fn a_process_that_closes_by_an_emission_is_cancelled_with_its_timer() {
    carried(LIMIT, |rig| async move {
        let acts = |_: &str| vec![emits("e1", 1), Act::AwaitsCancel, Act::EndsCancelled];
        let run = ran(&rig, &[PACK], acts, |_| async {}).await;
        let history = rig.history(&run).await;
        let program = program_of(&run, "pack");
        assert_eq!(cancelled(&history), [program.as_str()]);
        assert_eq!(places(&history, EventType::TimerCanceled).len(), 1);
        assert_eq!(places(&history, EventType::TimerFired).len(), 0);
        let status = ended_as(&rig, &program).await;
        assert_eq!(status, WorkflowExecutionStatus::Canceled);
    });
}

/// The attempt at a mounted process's work settles as `attempt.timed_out` at its deadline, counted from the instant at which its runner starts the program, and the program is asked to be cancelled.
///
/// Scenario: a run of `pack`, whose work may take 2 seconds, is started 5 seconds before its program begins; its program says nothing. A second process, `idle`, of the kind `ware.pack@1`, whose queue no worker takes, may take 2 seconds too. The run is carried to its end.
///
/// Expected behavior:
/// - the run's program's history holds two timers of 2 seconds, whole, and the end of each at its instant;
/// - each process closes on `failed`, with `attempt.timed_out`, `idle` too, whose program was started and which no worker took;
/// - the program of each is asked to be cancelled after its timer's end.
///
/// It breaks where the deadline is counted from the step's own instant, the start's for the first step: the timers are then of no length; and where no cancel is asked at the deadline.
#[test]
fn a_mounted_process_fails_at_its_deadline_and_is_cancelled() {
    carried(LIMIT, |rig| async move {
        let nodes = [("pack", "shop", 2), ("idle", "ware", 2)];
        let run = ran(&rig, &nodes, |_| vec![Act::Held], |_| async {}).await;
        let history = rig.history(&run).await;
        assert_eq!(timers(&history), [2, 2]);
        let fired = places(&history, EventType::TimerFired);
        assert_eq!(fired.len(), 2);
        let asked = EventType::RequestCancelExternalWorkflowExecutionInitiated;
        let asked = places(&history, asked);
        assert_eq!(asked.len(), 2);
        assert!(
            fired[0] < asked[0] && fired[1] < asked[1],
            "{fired:?} {asked:?}"
        );
        let mut cancelled = cancelled(&history);
        cancelled.sort_unstable();
        let mut programs = ["pack", "idle"].map(|node| program_of(&run, node));
        programs.sort_unstable();
        assert_eq!(cancelled, programs);

        let record = rig.record(&run).await;
        let closings = closings(&record, &nodes);
        assert_eq!(closings.len(), 2, "{closings:?}");
        for (node, port, payload) in closings {
            let error = (port, payload["type"].as_str().unwrap());
            assert_eq!(error, ("failed", "attempt.timed_out"), "{node}");
        }
    });
}

/// Temporal's request that a run's program be cancelled does not reach the program of its mounted process.
///
/// Scenario: a run of `pack` is carried until Temporal has said that its program started; the run's program is asked to be cancelled through Temporal's client; once a task of its has taken the request, the author's program is let go on, and emits on `packed`.
///
/// Expected behavior:
/// - the run's program's history holds the request, and one request alone to cancel another program, which comes after the emission;
/// - `pack` closed on `packed`.
#[test]
fn a_request_that_the_run_s_program_be_cancelled_does_not_reach_a_mounted_one() {
    carried(LIMIT, |rig| async move {
        let (acts, rigged) = (|_: &str| vec![Act::Held, emits("e1", 1)], &rig);
        let meanwhile = |run: RunId| async move {
            let _ = seen(rigged, &run, EventType::ChildWorkflowExecutionStarted, 1).await;
            rigged.cancel(&run).await;
            let _ = seen(rigged, &run, EventType::WorkflowExecutionCancelRequested, 1).await;
            let_go(rigged, &program_of(&run, "pack")).await;
        };
        let run = ran(&rig, &[PACK], acts, meanwhile).await;
        let history = rig.history(&run).await;
        let asked = EventType::RequestCancelExternalWorkflowExecutionInitiated;
        let (asked, emitted) = (
            places(&history, asked),
            places(&history, EventType::WorkflowExecutionSignaled),
        );
        assert_eq!((asked.len(), emitted.len()), (1, 1));
        assert!(emitted[0] < asked[0], "{emitted:?} {asked:?}");
        let record = rig.record(&run).await;
        assert_eq!(
            closings(&record, &[PACK]),
            [("pack", "packed", &json!({"parcel": 1}))]
        );
    });
}

/// Where Temporal refuses the start of a mounted process's program, since a program of its id is there, the run's program does not go on, and the server says so.
///
/// Scenario: a run of `pack` is started, with no worker of Temporal's; a program that is none of the run's is started under the id that the program of `pack` would have; the server's worker then serves until a task of the run's program has failed.
///
/// Expected behavior:
/// - the history of the run's program holds that the start failed, and then a task that failed;
/// - the server says at `error` that the program does not go on, since Temporal refuses the start of a mounted process's program.
///
/// It breaks where a start that is refused is taken as one that is answered: the run then waits for the deadline of a program that is another's.
#[test]
fn a_run_whose_mounted_process_s_id_is_taken_does_not_go_on() {
    listen();
    carried(LIMIT, |rig| async move {
        let document = deployed(&rig, &[PACK]);
        let graphs = graphs();
        let run = (rig.start_by(&document, &json!({}), &graphs, &Behind(BEHIND))).await;
        take_id(&rig, &program_of(&run, "pack")).await;
        let failed = EventType::WorkflowTaskFailed;
        let body = async {
            begins("the wait for a failed task of a run's program");
            loop {
                let history = rig.history(&run).await;
                if !places(&history, failed).is_empty() {
                    return history;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        };
        let history = rig.serving(&graphs, Box::pin(body)).await;
        let refused = places(&history, EventType::StartChildWorkflowExecutionFailed);
        assert_eq!(refused.len(), 1);
        assert!(refused[0] < places(&history, failed)[0]);
        let id = ProgramId::of(&shop(), &run);
        let said = said_with(id.as_str());
        let line = format!(
            "the program {} does not go on: Temporal refuses the start of a mounted process's program",
            id.as_str()
        );
        assert!(said.contains(&(Level::Error, line)), "{said:?}");
    });
}

/// Starts, under the id `program`, a program that is none of a run's, and that no worker takes.
pub(super) async fn take_id(rig: &Rig, program: &str) {
    let other = WorkflowStartOptions::new("elsewhere".to_owned(), program.to_owned());
    let started = rig.client.start_workflow(
        UntypedWorkflow::new("another"),
        raw(&json!({})).unwrap(),
        other.build(),
    );
    started.await.unwrap();
}

/// Signals the program of `run`, through the rig's client, `signal` with the one value `given`.
pub(in crate::carried) async fn said_to(
    rig: &Rig,
    run: &RunId,
    signal: &'static str,
    given: &Value,
) {
    let id = ProgramId::of(&shop(), run).as_str().to_owned();
    let program = rig.client.get_workflow_handle::<UntypedWorkflow>(id);
    let signal = UntypedSignal::<UntypedWorkflow>::new(signal);
    let options = WorkflowSignalOptions::default();
    (program.signal(signal, raw(given).unwrap(), options))
        .await
        .unwrap();
}
