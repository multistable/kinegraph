// SPDX-License-Identifier: Apache-2.0
//! The work of a mounted process under this runner, which mounts no program for it: the program asks Temporal for nothing, and settles the attempt as failed.

use std::time::Duration;

use check::Graph;
use kinegraph_runner::{case, graph_of};
use kinegraph_runner_temporal::{RECORD_WRITE, START_READ};
use runs::record::Status;
use serde_json::json;
use temporalio_common::protos::temporal::api::history::v1::history_event::Attributes;

use crate::kept_texts::kept;
use crate::shop;
use crate::temporal::{carried, graphs};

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

/// The manifest of the mounted process `shop.pack@1`, which closes on `packed`.
const PACK: &str = r#"{
  "manifest": 1,
  "kind": "shop.pack",
  "version": "1",
  "shape": "process",
  "description": "Pack an order.",
  "config": {"type": "object", "additionalProperties": false},
  "ports": {"packed": {"closes": true, "schema": {"type": "object"}}},
  "runner": "temporal",
  "timeout_seconds": 60
}"#;

/// Returns the manifests of the kinds that [`PACKED`] names and the engine does not hold: `shop.pack@1`, and the refund of the runners' cases.
fn manifests() -> Vec<&'static str> {
    let mut manifests = vec![PACK];
    manifests.extend(case("thin_big").unwrap().manifests);
    manifests
}

/// Returns the checked graph of [`PACKED`].
pub(crate) fn packed() -> Graph {
    graph_of(PACKED, &manifests()).unwrap()
}

/// The work of a mounted process is asked of nobody, since this build mounts no program under Temporal: the program settles its attempt as failed with `attempt.no_runner` (errors §3.1), and the run fails, with nothing to answer it.
///
/// Scenario: a run of a start and `pack`, of the mounted process `shop.pack@1`, with a refund after it on `packed`, is carried to its end, and its record and its program's history are read.
///
/// Expected behavior:
/// - the history holds no activity but the server's own, the reading of the start and two writes of the record, so no worker of any kind can have been handed that work; it holds no timer, and no other program that the run's started;
/// - the run fails with `run.unanswered_failure`, and the one attempt at `pack` holds `attempt.no_runner`, handed to nobody.
///
/// It breaks where the program asks for an activity for that work: no worker takes it, and the attempt fails once 60 seconds have passed, as `attempt.no_worker`.
#[test]
fn a_mounted_process_is_asked_of_nobody() {
    carried(LIMIT, |rig| async move {
        let revision = kept("packed", PACKED, &manifests());
        rig.deployments.deploy(&shop(), &[revision]);
        let graphs = graphs();
        let body = async {
            let run = rig.start_of(PACKED, &json!({}), &graphs).await;
            rig.skip_time(&run).await;
            rig.ended(&run).await;
            run
        };
        let run = rig.serving(&graphs, Box::pin(body)).await;

        let mut asked = Vec::new();
        for event in rig.history(&run).await {
            match event.attributes {
                Some(Attributes::ActivityTaskScheduledEventAttributes(activity)) => {
                    asked.push(activity.activity_type.unwrap().name);
                }
                Some(Attributes::TimerStartedEventAttributes(_)) => {
                    asked.push("a timer".to_owned());
                }
                Some(Attributes::StartChildWorkflowExecutionInitiatedEventAttributes(_)) => {
                    asked.push("a program".to_owned());
                }
                _ => {}
            }
        }
        assert_eq!(asked, [START_READ, RECORD_WRITE, RECORD_WRITE]);

        let record = rig.record(&run).await;
        let Status::Failed { error, ended_at: _ } = &record.run.status else {
            panic!("{:?}", record.run.status);
        };
        assert_eq!(error.error_type.0, "run.unanswered_failure");
        let pack = (record.firings.iter()).find(|firing| firing.node.0 == "pack");
        let work = pack.and_then(|pack| pack.work.as_ref()).unwrap();
        let attempts: Vec<_> = (work.attempts.iter())
            .map(|attempt| {
                let failure = attempt.failure.as_ref().unwrap();
                (failure.error.error_type.0.as_str(), &attempt.worker)
            })
            .collect();
        assert_eq!(attempts, [("attempt.no_runner", &None)]);
    });
}
