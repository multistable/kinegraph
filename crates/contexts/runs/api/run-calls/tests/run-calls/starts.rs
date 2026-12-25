// SPDX-License-Identifier: Apache-2.0
//! What `start` replies (API §4, §7.1; starts §2, §3): the start's verdict and its run as JSON, `start_refused` with its step, and each port's fault as `unavailable` or `internal_error`.

use serde_json::json;

use crate::{Server, keeping_deployments, keeping_runs, sent};

/// A start is replied to with its verdict and its run, as JSON with status 200: `started` where it made the run, and `duplicate`, with the same run, where its key names it; and the run is started by the principal that asked.
///
/// Scenario: in `shop`, where `orders` is live, a client sends `start` of `orders` with the key `order-42`, twice, as the development identity; then the run is read back.
///
/// Expected behavior:
/// - each reply has status 200 and is `application/json`, with `verdict` and `run` and nothing else;
/// - the first is `started`, and the second `duplicate`, with the first's run;
/// - the run's `started_by` is the development identity's name.
#[test]
fn a_start_is_replied_to_with_its_verdict_and_its_run() {
    let server = Server::shop(1);
    let body = r#"{"workflow": "orders", "key": "order-42"}"#;
    let [first, second] = [(); 2].map(|()| sent(&server, "/v1/spaces/shop/runs/start", body));

    for reply in [&first, &second] {
        assert_eq!(reply.status, 200);
        assert_eq!(reply.headers["content-type"], "application/json");
    }
    let run = first.json()["run"].clone();
    assert!(run.is_string());
    assert_eq!(first.json(), json!({"verdict": "started", "run": run}));
    assert_eq!(second.json(), json!({"verdict": "duplicate", "run": run}));
    let record = server.read(&json!({"run": run})).json();
    assert_eq!(record["run"]["started_by"], server.principal.name());
}

/// A start that its judging refuses is `start_refused`, with the step that refused it.
///
/// Scenario: in `shop`, where `orders` is live, `start` is asked of `refunds`, which is not.
///
/// Expected behavior:
/// - it is `start_refused`, with status 422, at the step `workflow` and with no violation.
#[test]
fn a_start_that_its_judging_refuses_is_start_refused() {
    let server = Server::shop(1);
    let reply = server.start(&json!({"workflow": "refunds"}));

    assert_eq!(reply.status, 422);
    assert_eq!(
        reply.problem(),
        ("start_refused".to_owned(), json!({"step": "workflow"}))
    );
}

/// Where what keeps the runs or the deployments did not serve the start, it is `unavailable`, with no `Retry-After`; where what it holds cannot be read back, `internal_error`.
///
/// Scenario: `start` of `orders` with a key is asked of a server whose runs' adapter is unavailable at every call, and of one where it is unreadable; then of one whose deployments' adapter is so, each.
///
/// Expected behavior:
/// - the unavailable are `unavailable`, with status 503 and no `Retry-After`;
/// - the unreadable are `internal_error`, with status 500.
#[test]
fn a_port_s_fault_replies_to_the_start_as_unavailable_or_internal_error() {
    let runs = |fault| {
        Server::over(
            keeping_runs::Keeping::with(fault),
            keeping_deployments::Keeping::default(),
            1,
        )
    };
    let deployments = |fault| {
        Server::over(
            keeping_runs::Keeping::default(),
            keeping_deployments::Keeping::with(fault),
            1,
        )
    };
    let servers = [
        (runs(keeping_runs::Fault::Unavailable), "unavailable"),
        (runs(keeping_runs::Fault::Unreadable), "internal_error"),
        (
            deployments(keeping_deployments::Fault::Unavailable),
            "unavailable",
        ),
        (
            deployments(keeping_deployments::Fault::Unreadable),
            "internal_error",
        ),
    ];
    for (server, reason) in servers {
        let reply = server.start(&json!({"workflow": "orders", "key": "order-42"}));
        let status = if reason == "unavailable" { 503 } else { 500 };
        assert_eq!(reply.status, status, "{reason}");
        assert_eq!(reply.problem().0, reason);
        assert_eq!(reply.headers.get("retry-after"), None, "{reason}");
    }
}
