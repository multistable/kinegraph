// SPDX-License-Identifier: Apache-2.0
//! The work of a mounted process under this runner (Temporal runner §6), a program that an author wrote (`author.rs`): how it is started, and how its deadline and a cancel end it (`started.rs`), what the run's program waits for before it ends (`ended.rs`), and what the run takes of the signals that it sends, in their order, over another worker too (`heard.rs`).

pub(super) mod author;
mod ended;
mod heard;
pub(super) mod started;

use std::time::Duration;

use check::Graph;
use kinegraph_runner::{case, graph_of};
use kinegraph_runs::RunId;
use kinegraph_runs::record::Record;
use serde_json::{Value, json};
use temporalio_common::protos::temporal::api::enums::v1::{EventType, WorkflowTaskFailedCause};
use temporalio_common::protos::temporal::api::history::v1::history_event::Attributes;
use temporalio_common::protos::temporal::api::history::v1::{
    HistoryEvent, StartChildWorkflowExecutionInitiatedEventAttributes,
};

use self::author::{Acts, authored};
use crate::history::{BEHIND, Behind};
use crate::kept_texts::kept;
use crate::limits::begins;
use crate::shop;
use crate::temporal::{Rig, graphs};

/// The time within which a test's run ends.
const LIMIT: Duration = Duration::from_secs(60);

/// A start; then `pack`, of the mounted process `shop.pack@1`; and then, once it closed on `packed`, `refund`, of the effect `shop.refund@1`.
const PACKED: &str = r#"{
  "kinegraph": 1,
  "name": "packed",
  "nodes": [
    {"id": "start", "kind": "on_start@1"},
    {"id": "pack", "kind": "shop.pack@1"},
    {"id": "refund", "kind": "shop.refund@1", "with": {"order_id": "o1"}}
  ],
  "edges": [
    {"from": "start", "to": "pack"},
    {"from": "pack", "port": "packed", "to": "refund"}
  ]
}"#;

/// The manifest of the mounted process `shop.pack@1`, which closes on `packed` and gives an attempt 20 seconds, as the runners' fixture has it.
const PACK: &str = include_str!("../../../../../ports/runner/cases/shop.pack.json");

/// Returns the checked graph of [`PACKED`], beside the manifests of `shop.pack@1` and of the refund of the runners' cases.
pub(crate) fn packed() -> Graph {
    let mut manifests = vec![PACK];
    manifests.extend(case("thin_big").unwrap().manifests);
    graph_of(PACKED, &manifests).unwrap()
}

/// A node of a mounted process in a test's workflow: its id, the namespace of its kind `pack`, and how long its work may take, in seconds.
type Node = (&'static str, &'static str, u32);

/// Returns the text of the manifest of the kind `pack` of `namespace`, a mounted process that closes on `packed` with a parcel's number, and whose one failure of its own, `torn` of the namespace, states the side that tore.
pub(super) fn manifest(namespace: &str) -> String {
    let whole = |member: &str| json!({"type": "object", "properties": {member: {"type": "integer"}}, "required": [member]});
    let torn = format!("{namespace}.torn");
    json!({
        "manifest": 1,
        "kind": format!("{namespace}.pack"),
        "version": "1",
        "shape": "process",
        "description": "Pack an order.",
        "config": {
            "type": "object",
            "properties": {"order_id": {"type": "string"}},
            "additionalProperties": false
        },
        "ports": {"packed": {"closes": true, "schema": whole("parcel")}},
        "failures": {torn: {"description": "The parcel tore.", "details": whole("side")}},
        "runner": "temporal",
        "timeout_seconds": 20
    })
    .to_string()
}

/// Deploys to `shop` the workflow `mounted`, of a start and each of `nodes` after it, each followed by a transform on each of its two ports, `packed` and `failed`, and returns its document.
fn deployed(rig: &Rig, nodes: &[Node]) -> String {
    let mut written = vec![json!({"id": "start", "kind": "on_start@1"})];
    let mut edges = Vec::new();
    for (id, namespace, seconds) in nodes {
        written.push(json!({
            "id": id,
            "kind": format!("{namespace}.pack@1"),
            "with": {"order_id": "o1"},
            "timeout_seconds": seconds,
        }));
        edges.push(json!({"from": "start", "to": id}));
        for port in ["packed", "failed"] {
            let after = format!("{id}_{port}");
            written.push(json!({"id": after, "kind": "transform@1", "with": {"value": 1}}));
            edges.push(json!({"from": id, "port": port, "to": after}));
        }
    }
    let document = json!({
        "kinegraph": 1, "name": "mounted", "nodes": written, "edges": edges,
        "output": {"done": true},
    })
    .to_string();
    let mut namespaces: Vec<&str> = nodes.iter().map(|(_, namespace, _)| *namespace).collect();
    namespaces.sort_unstable();
    namespaces.dedup();
    let manifests: Vec<String> = namespaces.into_iter().map(manifest).collect();
    let manifests: Vec<&str> = manifests.iter().map(String::as_str).collect();
    (rig.deployments).deploy(&shop(), &[kept("mounted", &document, &manifests)]);
    document
}

/// Carries a run of the workflow of `nodes` to its end, its start taken [`BEHIND`] the server's clock, while the author's programs do what `acts` gives and `meanwhile` is done of the run, and returns its id.
async fn ran<F: Future<Output = ()>>(
    rig: &Rig,
    nodes: &[Node],
    acts: Acts,
    meanwhile: impl FnOnce(RunId) -> F,
) -> RunId {
    let document = deployed(rig, nodes);
    let graphs = graphs();
    let body = authored(rig, acts, async {
        let run = (rig.start_by(&document, &json!({}), &graphs, &Behind(BEHIND))).await;
        meanwhile(run.clone()).await;
        rig.ended(&run).await;
        run
    });
    rig.serving(&graphs, Box::pin(body)).await
}

/// Returns the history of the program of `run` once it holds `count` events of `kind`, or more, and the end of a task after the last of them.
pub(crate) async fn seen(
    rig: &Rig,
    run: &RunId,
    kind: EventType,
    count: usize,
) -> Vec<HistoryEvent> {
    begins("the wait for an event of a run's program");
    loop {
        let history = rig.history(run).await;
        let after = (places(&history, kind).get(count - 1)).map(|at| &history[*at..]);
        let task = EventType::WorkflowTaskCompleted;
        if after.is_some_and(|after| !places(after, task).is_empty()) {
            return history;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Returns where the events of `kind` stand in `history`, in their order.
pub(super) fn places(history: &[HistoryEvent], kind: EventType) -> Vec<usize> {
    (history.iter().enumerate())
        .filter(|(_, event)| event.event_type() == kind)
        .map(|(at, _)| at)
        .collect()
}

/// Returns why each task of the program that `history` holds as failed did, but for one that asked for the program's end as something came for it, such as the end of a mounted process's program: Temporal refuses such a task's commands and hands it again, with what came.
pub(super) fn failures(history: &[HistoryEvent]) -> Vec<WorkflowTaskFailedCause> {
    let causes = history.iter().filter_map(|event| match &event.attributes {
        Some(Attributes::WorkflowTaskFailedEventAttributes(failed)) => Some(failed.cause()),
        _ => None,
    });
    causes
        .filter(|cause| *cause != WorkflowTaskFailedCause::UnhandledCommand)
        .collect()
}

/// Returns each start of a program that `history` holds, in their order.
fn starts(history: &[HistoryEvent]) -> Vec<&StartChildWorkflowExecutionInitiatedEventAttributes> {
    let starts = history.iter().filter_map(|event| match &event.attributes {
        Some(Attributes::StartChildWorkflowExecutionInitiatedEventAttributes(start)) => Some(start),
        _ => None,
    });
    starts.collect()
}

/// Returns the ids of the programs that `history` holds a request to cancel of, in their order.
fn cancelled(history: &[HistoryEvent]) -> Vec<String> {
    let cancels = history.iter().filter_map(|event| match &event.attributes {
        Some(Attributes::RequestCancelExternalWorkflowExecutionInitiatedEventAttributes(
            cancel,
        )) => Some(cancel.workflow_execution.clone().unwrap().workflow_id),
        _ => None,
    });
    cancels.collect()
}

/// Returns the lengths of the timers that `history` holds, in whole seconds, in their order, each of which is of no more than those.
fn timers(history: &[HistoryEvent]) -> Vec<i64> {
    let timers = history.iter().filter_map(|event| match &event.attributes {
        Some(Attributes::TimerStartedEventAttributes(timer)) => {
            let length = timer.start_to_fire_timeout.unwrap();
            assert_eq!(length.nanos, 0, "{length:?}");
            Some(length.seconds)
        }
        _ => None,
    });
    timers.collect()
}

/// Returns each token that a firing of `nodes` emitted, as `record` holds it: its node, its port and its payload, in their order.
fn closings<'a>(record: &'a Record, nodes: &[Node]) -> Vec<(&'a str, &'a str, &'a Value)> {
    (record.tokens.iter())
        .filter(|token| nodes.iter().any(|(id, _, _)| *id == token.node.0))
        .map(|token| (token.node.0.as_str(), token.port.0.as_str(), &token.payload))
        .collect()
}
