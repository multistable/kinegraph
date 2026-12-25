// SPDX-License-Identifier: Apache-2.0
//! How a reply that a call is answered with, and a problem that it is refused with, are read: past what they do not know, and as deep as a value in them may nest (bounds §1); the twin of the Python package's `test_server_read.py`.
//!
//! The calls are made to the test server of `desk.rs`, whose replies here are written as given, without judging them by their schema. How a call reaches its server is in `calls.rs`.

use kinegraph_sdk::{Answered, Class, Context, Server};
use runs::{BeatReplyRead, SettleReplyRead, TakeReply};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::beat;
use crate::aids::desk::{Desk, PROBLEM, answered, problem};
use crate::aids::given::{beat_body, job, ran, told};

/// Returns a `take` as a worker that carries `shop.order@1` asks it.
fn take() -> Value {
    json!({"protocol": 1, "name": "host", "build": "", "kinds": ["shop.order@1"], "max_jobs": 1, "wait_seconds": 60})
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
    let handed = job(
        "k1",
        "shop.order@1",
        Some("2026-12-22T12:00:00Z".to_owned()),
        None,
        &[],
    );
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
    let settle = json!({"protocol": 1, "key": "k1", "attempt": 1, "result": null});

    let answers = ran(async {
        (
            server
                .call::<TakeReply>(Context::Runs, "take", &take(), 0)
                .await,
            server
                .call::<BeatReplyRead>(Context::Runs, "beat", &beat_body(), 0)
                .await,
            server
                .call::<SettleReplyRead>(Context::Runs, "settle", &settle, 0)
                .await,
            server
                .call::<SettleReplyRead>(Context::Runs, "settle", &settle, 0)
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

/// A `take` reply whose job's configuration nests as deep as a value may is read: the configuration stands four levels below the reply's own object, past the 127 levels that `serde_json` reads by its default.
///
/// Scenario: what `take` answers holds one job whose configuration is an object that holds, under `deep`, lists nested 127 levels around the number 1, so that it nests 128 deep, the deepest that a value may (bounds §1); it is read.
///
/// Expected behavior:
/// - it reads as the reply, with that configuration.
#[test]
fn a_take_reply_whose_job_s_configuration_nests_as_deep_as_a_value_may_is_read() {
    let deep = (0..127).fold(json!(1), |inner, _| json!([inner]));
    let handed = job("k1", "shop.order@1", None, Some(json!({"deep": deep})), &[]);
    let reply = json!({"jobs": [handed]});
    let desk = Desk::serving(None);
    desk.reply(answered(200, &reply, &[]).unjudged());
    let server = Server::told(Some(&desk.address), Some("shop"), &told(&[])).unwrap();

    let answer = ran(async {
        server
            .call::<TakeReply>(Context::Runs, "take", &take(), 0)
            .await
    });

    assert_eq!(answer, Ok(read(&reply)));
}

/// A problem whose details nest as deep as a value may is read: its details stand one level below the problem's own object.
///
/// Scenario: a beat is refused `400` with a problem of `malformed` whose details hold, beside what the reason states, a member `deep` of lists nested 127 levels around the number 1, so that it nests 128 deep, the deepest that a value may (bounds §1), and the test server serves it unjudged.
///
/// Expected behavior:
/// - the call is refused with the problem's own class, reason and details.
#[test]
fn a_problem_whose_details_nest_as_deep_as_a_value_may_is_read() {
    let deep = (0..127).fold(json!(1), |inner, _| json!([inner]));
    let details = json!({"at": "", "expected": "a JSON object", "found": "array", "deep": deep});
    let desk = Desk::serving(None);
    desk.reply(
        answered(
            400,
            &problem(400, "invalid_input", "malformed", &details).unwrap(),
            &[PROBLEM],
        )
        .unjudged(),
    );
    let server = Server::told(Some(&desk.address), Some("shop"), &told(&[])).unwrap();

    let refusal = beat(&server, 0).unwrap_err();

    assert_eq!(
        (refusal.class(), refusal.reason(), refusal.details()),
        (
            Class::InvalidInput,
            "malformed",
            details.as_object().unwrap()
        )
    );
}
