// SPDX-License-Identifier: Apache-2.0
//! A test of the program over a history that was recorded: what Temporal's library gives a program that is carried on from its history, with no server.

use std::collections::{BTreeMap, BTreeSet};
use std::future::{Future, ready};
use std::num::{NonZeroU8, NonZeroU32, NonZeroUsize};
use std::sync::Arc;

use access::Space;
use deployments::Kept;
use graphs::{Digest, WorkflowName};
use kept_deployments::{Deployment, KeptDeployments, LiveKept, NotKept, NotRead};
use releases::Workflow;
use serde_json::Value;
use starting::CheckedGraphs;
use temporalio_client::WorkflowHistory;
use temporalio_sdk::workflow_replayer::{WorkflowReplayer, WorkflowReplayerOptions};
use tokio::sync::mpsc::unbounded_channel;

use super::Program;
use crate::Queues;

/// A run that is handed no message, as a program recorded it that takes none: the document and the manifest of its revision, the revision's digest, and the history of its program, without what Temporal kept of who carried it: the names of its clients and workers, the ids of their requests and the workers' build. The document has a wait of 5 seconds, two mounted processes and a receive. The wait's timer ended, and the program was signalled that the first process emitted, in one task, which a second worker took from the history; and a third took the signal of the second process, by which the run ended.
///
/// Such a history is recorded by a test of this crate's `tests/runner-temporal`, written for it and not kept, on the build whose history is wanted: it carries the run as the other tests do, reads the events of the program with the rig's `history`, and writes them with serde as the value of `history`, `{"events": [...]}`, beside the document, the manifest and the digest. Each `identity`, each `request_id` and each `worker_version` is then emptied, and every other field is read for a name of the machine.
const RECORDED: &str = include_str!("../../histories/no_message.json");

/// What keeps the one revision of a test, and serves no other call.
struct One(Kept);

impl KeptDeployments for One {
    fn live(&self, _: &Space) -> impl Future<Output = Result<LiveKept, NotRead>> + Send {
        ready(Err(NotRead::Unavailable))
    }

    fn revisions(
        &self,
        _: &Space,
        _: &BTreeSet<(WorkflowName, Digest)>,
    ) -> impl Future<Output = Result<Vec<Kept>, NotRead>> + Send {
        ready(Ok(vec![self.0.clone()]))
    }

    fn workflows(
        &self,
        _: &Space,
        _: Option<&WorkflowName>,
        _: NonZeroU8,
    ) -> impl Future<Output = Result<Vec<Workflow>, NotRead>> + Send {
        ready(Err(NotRead::Unavailable))
    }

    fn live_of(
        &self,
        _: &Space,
        _: &WorkflowName,
    ) -> impl Future<Output = Result<Option<Digest>, NotRead>> + Send {
        ready(Err(NotRead::Unavailable))
    }

    fn keep(
        &self,
        _: &Space,
        _: &Deployment,
    ) -> impl Future<Output = Result<NonZeroU32, NotKept>> + Send {
        ready(Err(NotKept::Unavailable))
    }

    fn deployment(
        &self,
        _: &Space,
        _: NonZeroU32,
    ) -> impl Future<Output = Result<Option<releases::Deployment>, NotRead>> + Send {
        ready(Err(NotRead::Unavailable))
    }
}

/// A run whose program's history holds no message is carried on from it as it was: the program asks Temporal for the same things, in the same tasks, in the same order.
///
/// Scenario: the program is carried through the whole of [`RECORDED`] by Temporal's library, as where a worker takes a program up from its history, over a map that holds the revision's graph.
///
/// Expected behavior:
/// - the library finds that what the program asks for is what the history holds, from its first task to its end.
///
/// It breaks where the program asks for anything more, such as a timer, and where it takes the end of a timer before the signal of its task.
#[test]
fn a_history_with_no_message_is_carried_on_as_it_was() {
    let recorded: Value = serde_json::from_str(RECORDED).unwrap();
    let text = |of: &str| recorded[of].as_str().unwrap().to_owned();
    let revision: Digest = text("revision").parse().unwrap();
    let workflow = WorkflowName::written("packed").unwrap();
    let kept = One(Kept {
        workflow: workflow.clone(),
        digest: revision.clone(),
        document: text("document"),
        manifests: vec![text("manifest")],
    });
    let history = WorkflowHistory::from_json(recorded["history"].to_string().as_bytes()).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let replayed = runtime.block_on(async {
        let graphs = Arc::new(CheckedGraphs::new(NonZeroUsize::MIN));
        let space: Space = "shop".parse().unwrap();
        let held = graphs.graph(&kept, &space, &workflow, &revision).await;
        held.unwrap();
        let (loads, _asked) = unbounded_channel();
        let queues = Queues::new("kinegraph".to_owned(), BTreeMap::new());
        let options = WorkflowReplayerOptions::new()
            .register_workflow_with_factory(move || {
                Program::new(Arc::clone(&graphs), loads.clone(), queues.clone(), None)
            })
            .unwrap()
            .build();
        let replayer = WorkflowReplayer::new(options).unwrap();
        replayer.replay_workflow(history).await
    });
    replayed.unwrap();
}
