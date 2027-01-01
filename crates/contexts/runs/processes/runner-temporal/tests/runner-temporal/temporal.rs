// SPDX-License-Identifier: Apache-2.0
//! What a test of the program is handed: Temporal's development server, as `dev_server.rs` starts it, and a client of it; the ports' adapters in memory, with the revision of a case deployed; the server's own worker of Temporal's over them, which a test runs while it waits; and the run's record as the store keeps it.

use std::collections::BTreeMap;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use futures_util::future::join;
use kinegraph_graphs::Digest;
use kinegraph_runner::{Case, Clock, Observed, Ran, Runner, observed};
use kinegraph_runner_temporal::{ProgramId, Queues, ServerWorker, StepTold, TemporalRunner};
use kinegraph_runs::record::Record;
use kinegraph_runs::{RunId, Start, StartReply};
use kinegraph_starting::{CheckedGraphs, Waiters, start};
use runs_clock::SystemClock;
use temporalio_client::tonic::Request;
use temporalio_client::{
    Client, WorkflowCancelOptions, WorkflowDescribeOptions, WorkflowGetResultOptions,
};
use temporalio_common::UntypedWorkflow;
use temporalio_common::protos::temporal::api::common::v1::{TimeSkippingConfig, WorkflowExecution};
use temporalio_common::protos::temporal::api::history::v1::HistoryEvent;
use temporalio_common::protos::temporal::api::workflow::v1::WorkflowExecutionOptions;
use temporalio_common::protos::temporal::api::workflowservice::v1::{
    GetWorkflowExecutionHistoryRequest, UpdateWorkflowExecutionOptionsRequest,
};
use temporalio_sdk::Runtime;
use temporalio_sdk::runtime::RuntimeOptions;
use temporalio_sdk::workflow_interceptors::WorkflowInterceptorConstructor;
use tokio::sync::mpsc::UnboundedSender;

use crate::deployed::Deployed;
use crate::dev_server::{DevServer, NAMESPACE};
use crate::kept_texts::kept;
use crate::limits::{begins, within};
use crate::shop;
use crate::stored::Stored;

/// The name of the principal that starts each run.
const PRINCIPAL: &str = "ci-bot";

/// What a test of the program is handed, over one development server.
pub(crate) struct Rig {
    /// A client of the server.
    pub(crate) client: Client,
    /// What keeps the runs and their starts.
    pub(crate) store: Arc<Stored>,
    /// What keeps the deployments.
    pub(crate) deployments: Arc<Deployed>,
    /// The queues: the server's, `kinegraph`, and none of a namespace's own.
    pub(crate) queues: Queues,
    /// Where each run's program tells each step that it makes, where the test watches.
    pub(crate) watcher: Option<UnboundedSender<StepTold>>,
    /// What stands before each call of Temporal's library that a run's program makes, where the test, which then watches no step, puts one there.
    pub(crate) interceptor: Option<WorkflowInterceptorConstructor>,
    /// The held `read`s, which each write of a record wakes.
    pub(crate) waiters: Arc<Waiters>,
}

/// Runs `test` over a store that loses no write: [`carried_over`] of [`Stored::default`].
pub(crate) fn carried<F: Future<Output = ()>>(limit: Duration, test: impl FnOnce(Rig) -> F) {
    carried_over(Stored::default(), limit, test);
}

/// Runs `test` on tokio's runtime of many threads, over `store`, with a development server of its own, which is stopped once the test ends, and fails as [`within`] does where the test has not ended within `limit`, its server's start counted.
pub(crate) fn carried_over<F: Future<Output = ()>>(
    store: Stored,
    limit: Duration,
    test: impl FnOnce(Rig) -> F,
) {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let tested = async {
            let (_server, client) = DevServer::answering().await;
            let rig = Rig {
                client,
                store: Arc::new(store),
                deployments: Arc::new(Deployed::default()),
                queues: Queues::new("kinegraph".to_owned(), BTreeMap::new()),
                watcher: None,
                interceptor: None,
                waiters: Arc::default(),
            };
            test(rig).await;
        };
        within(limit, "the test", tested).await;
    });
}

impl Rig {
    /// Deploys the case's workflow, under the name that its document gives it, to the space `shop`.
    pub(crate) fn deploy(&self, case: &Case) {
        let document: serde_json::Value = serde_json::from_str(case.document).unwrap();
        let name = document["name"].as_str().unwrap();
        self.deployments
            .deploy(&shop(), &[kept(name, case.document, case.manifests)]);
    }

    /// Runs the server's own worker over `graphs` while `body` runs, stops it once `body` ends, and returns what `body` returns.
    pub(crate) async fn serving<T>(
        &self,
        graphs: &Arc<CheckedGraphs>,
        body: impl Future<Output = T>,
    ) -> T {
        let runtime = Runtime::from_current_tokio(RuntimeOptions::default()).unwrap();
        let client = self.client.clone();
        let store = Arc::clone(&self.store);
        let deployments = Arc::clone(&self.deployments);
        let (graphs, waiters) = (Arc::clone(graphs), Arc::clone(&self.waiters));
        let queues = &self.queues;
        let worker = if let Some(watcher) = self.watcher.clone() {
            ServerWorker::watched(
                &runtime,
                client,
                queues,
                store,
                deployments,
                graphs,
                waiters,
                watcher,
            )
        } else if let Some(interceptor) = self.interceptor.clone() {
            ServerWorker::intercepted(
                &runtime,
                client,
                queues,
                store,
                deployments,
                graphs,
                waiters,
                interceptor,
            )
        } else {
            ServerWorker::new(
                &runtime,
                client,
                queues,
                store,
                deployments,
                graphs,
                waiters,
            )
        }
        .unwrap();
        let stop = worker.stopper();
        let watched = async {
            let answer = body.await;
            stop();
            begins("the stop of the server's worker");
            answer
        };
        let (served, answer) = join(worker.serve(), watched).await;
        served.unwrap();
        answer
    }

    /// Starts the case's run in `shop` through `runs`' start, carried out by the Temporal runner, at the server's clock, over `graphs`, and returns its id.
    pub(crate) async fn start(&self, case: &Case, graphs: &CheckedGraphs) -> RunId {
        self.start_of(case.document, &case.event, graphs).await
    }

    /// Starts a run of the workflow that `document` names in `shop`, with the event `event`, as [`Rig::start`] does, and returns its id.
    pub(crate) async fn start_of(
        &self,
        document: &str,
        event: &serde_json::Value,
        graphs: &CheckedGraphs,
    ) -> RunId {
        self.start_by(document, event, graphs, &SystemClock).await
    }

    /// Starts a run of the workflow that `document` names in `shop`, with the event `event`, as [`Rig::start`] does, at `clock`'s time, and returns its id.
    pub(crate) async fn start_by(
        &self,
        document: &str,
        event: &serde_json::Value,
        graphs: &CheckedGraphs,
        clock: &impl Clock,
    ) -> RunId {
        self.start_with(document, event, graphs, clock, &self.runner())
            .await
    }

    /// Starts a run of the workflow that `document` names in `shop`, with the event `event`, as [`Rig::start`] does, at `clock`'s time, carried out by `runner`, and returns its id.
    pub(crate) async fn start_with(
        &self,
        document: &str,
        event: &serde_json::Value,
        graphs: &CheckedGraphs,
        clock: &impl Clock,
        runner: &impl Runner,
    ) -> RunId {
        begins("the start of a run");
        let document: serde_json::Value = serde_json::from_str(document).unwrap();
        let body = Start {
            workflow: serde_json::from_value(document["name"].clone()).unwrap(),
            event: event.as_object().cloned(),
            key: None,
            labels: None,
            trigger: None,
        };
        let (deployments, space) = (&*self.deployments, shop());
        let started = start(
            &*self.store,
            deployments,
            graphs,
            runner,
            clock,
            &space,
            PRINCIPAL,
            &body,
        );
        let StartReply { run, .. } = started.await.unwrap();
        run
    }

    /// Asks the server to skip time for the program of `run`, where nothing of the program's is in flight.
    pub(crate) async fn skip_time(&self, run: &RunId) {
        begins("the skip of time");
        let options = WorkflowExecutionOptions {
            time_skipping_config: Some(TimeSkippingConfig {
                enabled: true,
                ..TimeSkippingConfig::default()
            }),
            ..WorkflowExecutionOptions::default()
        };
        let mut request = UpdateWorkflowExecutionOptionsRequest {
            namespace: NAMESPACE.to_owned(),
            workflow_execution: Some(WorkflowExecution {
                workflow_id: ProgramId::of(&shop(), run).as_str().to_owned(),
                run_id: String::new(),
            }),
            workflow_execution_options: Some(options),
            ..UpdateWorkflowExecutionOptionsRequest::default()
        };
        request.update_mask = Some(mask());
        if let Some(mask) = request.update_mask.as_mut() {
            mask.paths.push("time_skipping_config".to_owned());
        }
        let mut service = self.client.connection().workflow_service();
        service
            .update_workflow_execution_options(Request::new(request))
            .await
            .unwrap();
    }

    /// Waits until the program of `run` has ended, and fails as [`Rig::ended_of`] does, naming the program.
    pub(crate) async fn ended(&self, run: &RunId) {
        self.ended_of("the program", run).await;
    }

    /// Waits until the program of `run`, which `of` names, has ended, and fails where it did not end by its end, saying `of` and what Temporal answered of its result.
    pub(crate) async fn ended_of(&self, of: &str, run: &RunId) {
        begins("the wait for the end of a run's program");
        let id = ProgramId::of(&shop(), run).as_str().to_owned();
        let handle = self.client.get_workflow_handle::<UntypedWorkflow>(id);
        let result = handle.get_result(WorkflowGetResultOptions::default());
        if let Err(answered) = result.await {
            panic!("{of} did not end by its end: Temporal answered {answered:?}");
        }
    }

    /// Asks Temporal, through the rig's client, that the program of `run` be cancelled.
    pub(crate) async fn cancel(&self, run: &RunId) {
        begins("the request that a run's program be cancelled");
        let id = ProgramId::of(&shop(), run).as_str().to_owned();
        let handle = self.client.get_workflow_handle::<UntypedWorkflow>(id);
        handle
            .cancel(WorkflowCancelOptions::default())
            .await
            .unwrap();
    }

    /// Returns the events of the history of the program of `run`, in their order, each of its pages read.
    pub(crate) async fn history(&self, run: &RunId) -> Vec<HistoryEvent> {
        let mut service = self.client.connection().workflow_service();
        let mut events = Vec::new();
        let mut next_page_token = Vec::new();
        loop {
            let request = GetWorkflowExecutionHistoryRequest {
                namespace: NAMESPACE.to_owned(),
                execution: Some(WorkflowExecution {
                    workflow_id: ProgramId::of(&shop(), run).as_str().to_owned(),
                    run_id: String::new(),
                }),
                next_page_token,
                ..GetWorkflowExecutionHistoryRequest::default()
            };
            let reply = service.get_workflow_execution_history(Request::new(request));
            let reply = reply.await.unwrap().into_inner();
            events.extend(
                reply
                    .history
                    .map_or_else(Vec::new, |history| history.events),
            );
            if reply.next_page_token.is_empty() {
                return events;
            }
            next_page_token = reply.next_page_token;
        }
    }

    /// Returns the record of `run` of `shop` as the store keeps it.
    pub(crate) async fn record(&self, run: &RunId) -> Record {
        let space = shop();
        let parts = kinegraph_kept_runs::KeptRuns::parts(&*self.store, &space, run, None);
        let parts = parts.await.unwrap().unwrap();
        Record::from_parts(parts.number, &parts.parts).unwrap()
    }

    /// Returns the Temporal runner over the rig's client and the server's queue.
    pub(crate) fn runner(&self) -> TemporalRunner {
        TemporalRunner::over(self.client.clone(), self.queues.server().to_owned())
    }

    /// Returns the id of the execution that the program's id of `run` names now.
    pub(crate) async fn execution(&self, run: &RunId) -> String {
        let id = ProgramId::of(&shop(), run).as_str().to_owned();
        let handle = self.client.get_workflow_handle::<UntypedWorkflow>(id);
        let described = handle
            .describe(WorkflowDescribeOptions::default())
            .await
            .unwrap();
        let info = described.raw_description.workflow_execution_info.unwrap();
        info.execution.unwrap().run_id
    }

    /// Returns the digest of the revision of `run`, as its record holds it.
    pub(crate) async fn revision(&self, run: &RunId) -> Digest {
        self.record(run).await.run.revision
    }

    /// Returns what the runners' suite compares of the record of `run`, and of no command and no answer.
    pub(crate) async fn observed(&self, run: &RunId) -> Observed {
        let record = self.record(run).await;
        observed(&Ran {
            run: run.clone(),
            record,
            replies: Vec::new(),
            commands: None,
        })
    }
}

/// Returns an empty mask of a request's fields, or any value of its type's default: Temporal's crates give no path to the type of a mask of fields, which `prost-wkt-types` makes.
fn mask<T: Default>() -> T {
    T::default()
}

/// Returns what the suite expects of `case`, its commands left out, which a driver that shows none is not held to.
pub(crate) fn expected(case: &Case) -> Observed {
    Observed {
        commands: None,
        ..case.expected.clone()
    }
}

/// Returns an empty map of checked graphs, which holds up to 16.
pub(crate) fn graphs() -> Arc<CheckedGraphs> {
    Arc::new(CheckedGraphs::new(std::num::NonZeroUsize::new(16).unwrap()))
}
