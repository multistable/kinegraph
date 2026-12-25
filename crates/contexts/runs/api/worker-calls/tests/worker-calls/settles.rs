// SPDX-License-Identifier: Apache-2.0
//! What `settle` replies (API §7.1; worker §3): the runner's verdict, as JSON, and the violation beside `violated`.

use serde_json::json;

use crate::{Server, on_one_thread, settling};

/// A `settle` is replied to with each of the runner's verdicts: `accepted` where the settlement passed, `violated` with its violation where it did not, `ended` where the attempt had ended, and `unknown` of an attempt that the runner does not know.
///
/// Scenario: in `shop`, two runs of the thin workflow are started with an order of 500 cents, and their refunds' first attempts are handed to a worker; the worker settles the first with the refund's result, and the second with a result whose `refund_id` is a number, which the refund's port does not take; then settles the first again, and settles a job that no run has.
///
/// Expected behavior:
/// - each is replied to with status 200, as `application/json`;
/// - the first with `{"verdict": "accepted"}`; the second with `violated` and, beside it alone, its violation at `/refund_id`, which found a number; the third with `{"verdict": "ended"}`; and the fourth with `{"verdict": "unknown"}`.
#[test]
fn a_settle_is_replied_to_with_each_verdict() {
    on_one_thread(async {
        let server = Server::new().await;
        let _ = server.started().await;
        let _ = server.started().await;
        let jobs = server.handed().await;
        assert_eq!(jobs.len(), 2, "{jobs:?}");
        let (passing, breaking) = (
            json!({"result": {"refund_id": "r1"}}),
            json!({"result": {"refund_id": 7}}),
        );

        let accepted = server.settle(&settling(&jobs[0], &passing)).await;
        let violated = server.settle(&settling(&jobs[1], &breaking)).await;
        let ended = server.settle(&settling(&jobs[0], &passing)).await;
        let never = json!({"key": "[\"elsewhere\"]", "attempt": 1});
        let unknown = server.settle(&settling(&never, &passing)).await;

        for reply in [&accepted, &violated, &ended, &unknown] {
            assert_eq!(reply.status, 200, "{}", reply.json());
            assert_eq!(reply.headers["content-type"], "application/json");
        }
        assert_eq!(accepted.json(), json!({"verdict": "accepted"}));
        assert_eq!(ended.json(), json!({"verdict": "ended"}));
        assert_eq!(unknown.json(), json!({"verdict": "unknown"}));
        let violated = violated.json();
        let members: Vec<&String> = violated.as_object().unwrap().keys().collect();
        assert_eq!(members, ["verdict", "violation"]);
        assert_eq!(violated["verdict"], "violated");
        assert_eq!(
            (
                &violated["violation"]["at"],
                &violated["violation"]["found"]
            ),
            (&json!("/refund_id"), &json!("number"))
        );
    });
}
