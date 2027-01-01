// SPDX-License-Identifier: Apache-2.0
//! The program of a mounted process as an author writes one of Temporal's library alone: it reads its one argument, does what the test gives for its node, one act after another, and says each signal to the program that the argument's space and run name (Temporal runner §6). A worker of the test's own serves it, on the queue of the namespace `shop`.

use futures_util::future::join;
use kinegraph_runner_temporal::raw;
use serde_json::{Value, json};
use temporalio_client::{UntypedSignal, WorkflowSignalOptions};
use temporalio_common::UntypedWorkflow;
use temporalio_common::data_converters::RawValue;
use temporalio_macros::{workflow, workflow_methods};
use temporalio_sdk::runtime::RuntimeOptions;
use temporalio_sdk::{
    Runtime, SignalWorkflowOptions, SyncWorkflowContext, WaitConditionOptions, Worker,
    WorkerOptions, WorkflowCancellationToken, WorkflowContext, WorkflowResult, WorkflowTermination,
};

use crate::temporal::Rig;

/// The signal of an emission.
pub(crate) const EMISSION: &str = "kinegraph.emission";

/// The signal of a program's end.
pub(crate) const ENDED: &str = "kinegraph.ended";

/// One thing that an author's program does.
pub(crate) enum Act {
    /// It sends the signal named, whose one value is the one given, with the program's own job as its `job` where it is an object that holds none, and waits until Temporal has it.
    Says(&'static str, Value),
    /// It waits until the test lets it go on ([`let_go`]).
    Held,
    /// It waits until Temporal asks that it be cancelled, and goes on.
    AwaitsCancel,
    /// It ends as cancelled.
    EndsCancelled,
}

/// What the program of each node does, by the node's id.
pub(crate) type Acts = fn(&str) -> Vec<Act>;

/// Returns the act of emitting `parcel` on `packed` under `id`.
pub(crate) fn emits(id: &str, parcel: u32) -> Act {
    let given = json!({"id": id, "port": "packed", "payload": {"parcel": parcel}});
    Act::Says(EMISSION, given)
}

/// The author's program.
#[workflow]
pub(crate) struct Pack {
    /// What it does.
    acts: Acts,
    /// Whether the test has let it go on.
    let_go: bool,
}

#[workflow_methods(factory_only)]
impl Pack {
    /// Does what the test gives for the node that `argument` names, and ends with a value that nobody reads.
    #[run(name = "shop.pack@1")]
    pub(crate) async fn run(
        ctx: &mut WorkflowContext<Self>,
        argument: RawValue,
    ) -> WorkflowResult<RawValue> {
        let argument: Value = serde_json::from_slice(&argument.payloads[0].data).unwrap();
        let of = |member: &str| argument[member].as_str().unwrap().to_owned();
        let run = ctx.external_workflow(format!("{}/{}", of("space"), of("run")), None);
        for act in ctx.state(|pack| (pack.acts)(&of("node"))) {
            match act {
                Act::Says(signal, mut value) => {
                    if let Some(members) = value.as_object_mut() {
                        members.entry("job").or_insert(argument["key"].clone());
                    }
                    let signal = UntypedSignal::<UntypedWorkflow>::new(signal);
                    let options = SignalWorkflowOptions::builder()
                        .cancellation_token(WorkflowCancellationToken::new())
                        .build();
                    let _ = run.signal(signal, raw(&value).unwrap(), options).await;
                }
                Act::Held => {
                    let options = WaitConditionOptions::builder()
                        .cancellation_token(WorkflowCancellationToken::new())
                        .build();
                    let _ = ctx
                        .wait_condition_with_options(|pack| pack.let_go, options)
                        .await;
                }
                Act::AwaitsCancel => {
                    ctx.cancelled().await;
                }
                Act::EndsCancelled => return Err(WorkflowTermination::cancelled()),
            }
        }
        Ok(raw(&json!({"read_by": "nobody"})).unwrap())
    }

    /// Lets the program go on.
    #[signal(name = "go")]
    pub(crate) fn go(&mut self, _ctx: &mut SyncWorkflowContext<Self>, _given: RawValue) {
        self.let_go = true;
    }
}

/// Lets the author's program of the id `program` go on where it is held.
pub(crate) async fn let_go(rig: &Rig, program: &str) {
    let program = (rig.client).get_workflow_handle::<UntypedWorkflow>(program.to_owned());
    let go = UntypedSignal::<UntypedWorkflow>::new("go");
    let options = WorkflowSignalOptions::default();
    (program.signal(go, raw(&json!({})).unwrap(), options))
        .await
        .unwrap();
}

/// Runs the author's worker, whose programs do what `acts` gives, while `body` runs, and returns what `body` returns.
pub(crate) async fn authored<T>(rig: &Rig, acts: Acts, body: impl Future<Output = T>) -> T {
    let runtime = Runtime::from_current_tokio(RuntimeOptions::default()).unwrap();
    let options = WorkerOptions::new("shop".to_owned())
        .register_workflow_with_factory(move || Pack {
            acts,
            let_go: false,
        })
        .unwrap()
        .build();
    let mut worker = Worker::new(&runtime, rig.client.clone(), options).unwrap();
    let stop = worker.shutdown_handle();
    let watched = async {
        let answer = body.await;
        stop();
        answer
    };
    let (served, answer) = join(worker.run(), watched).await;
    served.unwrap();
    answer
}
