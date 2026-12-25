// SPDX-License-Identifier: Apache-2.0
//! What `beat` replies (API §7.1; worker §3, §4): the runner's verdict, as JSON.

use serde_json::json;

use crate::{Server, beating, on_one_thread, settling};

/// A `beat` is replied to with each of the runner's verdicts: `go_on` while the attempt is the worker's, `stop` once it has ended, and `unknown` of an attempt that the runner does not know.
///
/// Scenario: in `shop`, a run of the thin workflow is started with an order of 500 cents, and its refund's first attempt is handed to a worker; the worker beats it, settles it with the refund's result, and beats it again; and beats a job that no run has.
///
/// Expected behavior:
/// - each is replied to with status 200, as `application/json`;
/// - the first with `{"verdict": "go_on"}`, the second with `{"verdict": "stop"}`, and the third with `{"verdict": "unknown"}`.
#[test]
fn a_beat_is_replied_to_with_each_verdict() {
    on_one_thread(async {
        let server = Server::new().await;
        let _ = server.started().await;
        let job = server.handed().await.remove(0);

        let go_on = server.beat(&beating(&job)).await;
        let settled = server
            .settle(&settling(&job, &json!({"result": {"refund_id": "r1"}})))
            .await;
        assert_eq!(settled.json(), json!({"verdict": "accepted"}));
        let _ = server.runner.idle().await.unwrap();
        let stop = server.beat(&beating(&job)).await;
        let unknown = server
            .beat(&beating(&json!({"key": "[\"elsewhere\"]", "attempt": 1})))
            .await;

        for (reply, verdict) in [(go_on, "go_on"), (stop, "stop"), (unknown, "unknown")] {
            assert_eq!(reply.status, 200, "{verdict}");
            assert_eq!(reply.headers["content-type"], "application/json");
            assert_eq!(reply.json(), json!({"verdict": verdict}), "{verdict}");
        }
    });
}
