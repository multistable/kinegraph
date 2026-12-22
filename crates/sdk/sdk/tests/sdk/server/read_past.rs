// SPDX-License-Identifier: Apache-2.0
//! How a reply that a call is answered with is read, past what it does not know; the twin of the Python package's `test_server_read.py`.
//!
//! The calls are made to the test server of `desk.rs`, whose replies here are written as given, without judging them by their schema. How a call reaches its server is in `calls.rs`.

use kinegraph_sdk::{Answered, Context, Server};
use runs::{BeatReply, SettleReply, TakeReply};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::beat_body;
use crate::aids::desk::{Desk, answered};
use crate::aids::given::{ran, told};

/// Returns the first attempt at a job of `shop.order@1`, as `take` hands it out.
fn job() -> Value {
    json!({
        "key": "k1",
        "attempt": 1,
        "kind": "shop.order",
        "version": "1",
        "run": "r1",
        "node": "n1",
        "tag": "t1",
        "space": "shop",
        "given": {"config": {"order_id": "o1"}},
        "secrets": [],
        "deadline": "2026-12-22T12:00:00Z",
        "trace": format!("00-{}-{}-01", "1".repeat(32), "2".repeat(16)),
    })
}

/// Returns a value read as a reply's type, as the test's own expectation.
fn read<R: DeserializeOwned>(value: &Value) -> Answered<R> {
    Answered {
        reply: serde_json::from_value(value.clone()).unwrap(),
    }
}

/// A member that a reply does not know is read past, at any depth (API §9).
///
/// Scenario: what `take` answers, with a member more at the reply, at its job and under the job's `given`; what `beat` answers with a member more; and what `settle` answers with `violated`, with a member more at the reply and in its violation, and `accepted` beside a violation that it does not take, are read.
///
/// Expected behavior:
/// - each reads as the reply without the member: the job, `go_on`, the violation, and `accepted`.
#[test]
fn a_member_that_a_reply_does_not_know_is_read_past() {
    let handed = job();
    let mut later = handed.clone();
    later["later"] = json!({"a": [1]});
    later["given"]["later"] = Value::Null;
    let violation = json!({"at": "/slip_id", "expected": "a text", "found": "number"});
    let violated = json!({"verdict": "violated", "violation": violation});
    let more = json!({
        "verdict": "violated",
        "later": "text",
        "violation": {"at": "/slip_id", "expected": "a text", "found": "number", "later": true},
    });
    let desk = Desk::serving(None);
    for reply in [
        json!({"jobs": [later], "later": 1}),
        json!({"verdict": "go_on", "later": 1}),
        more,
        json!({"verdict": "accepted", "violation": violation}),
    ] {
        desk.reply(answered(200, &reply, &[]).unjudged());
    }
    let server = Server::told(Some(&desk.address), Some("shop"), &told(&[])).unwrap();
    let take = json!({"protocol": 1, "name": "host", "build": "", "kinds": ["shop.order@1"], "max_jobs": 1, "wait_seconds": 60});
    let settle = json!({"protocol": 1, "key": "k1", "attempt": 1, "result": null});

    let answers = ran(async {
        (
            server
                .call::<TakeReply>(Context::Runs, "take", &take, 0)
                .await,
            server
                .call::<BeatReply>(Context::Runs, "beat", &beat_body(), 0)
                .await,
            server
                .call::<SettleReply>(Context::Runs, "settle", &settle, 0)
                .await,
            server
                .call::<SettleReply>(Context::Runs, "settle", &settle, 0)
                .await,
        )
    });

    assert_eq!(
        answers,
        (
            Ok(read(&json!({"jobs": [handed]}))),
            Ok(read(&json!({"verdict": "go_on"}))),
            Ok(read(&violated)),
            Ok(read(&json!({"verdict": "accepted"}))),
        )
    );
}
