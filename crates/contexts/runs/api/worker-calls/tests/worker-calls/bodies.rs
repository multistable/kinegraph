// SPDX-License-Identifier: Apache-2.0
//! The bodies of `take`, `beat` and `settle` as the calls read them (API §1, §3, §4; types §2.5): a protocol's version that this build does not speak is refused before anything else of the body; every body that the formats' readers refuse is refused first, `malformed` at its place, by the worker's published schema, in the validator's words; and each call needs the permission `work`, which access's judge holds a request to before the call reads its body.

use access::Role;
use output::worker_schema;
use runs::{Beat, Settle, Take};
use serde_json::{Value, json};
use validator::Validator;

use crate::{Server, beating, on_one_thread, sent, settling, taken};

/// One of the three calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Of {
    /// `take`.
    Take,
    /// `beat`.
    Beat,
    /// `settle`.
    Settle,
}

impl Of {
    /// The three calls.
    const ALL: [Self; 3] = [Self::Take, Self::Beat, Self::Settle];

    /// Returns the call's name, as its address ends.
    const fn name(self) -> &'static str {
        match self {
            Self::Take => "take",
            Self::Beat => "beat",
            Self::Settle => "settle",
        }
    }

    /// Returns a body of the call that the schema passes and its reader reads: a `take` that waits for nothing, and a `beat` and a `settle` with the refund's result, of a job that no run has.
    fn whole(self) -> Value {
        let job = json!({"key": "[\"elsewhere\"]", "attempt": 1});
        match self {
            Self::Take => taken(None),
            Self::Beat => beating(&job),
            Self::Settle => settling(&job, &json!({"result": {"refund_id": "r1"}})),
        }
    }
}

/// Returns whether the formats' reader of the body of `call` reads `body`.
fn is_read(call: Of, body: &Value) -> bool {
    match call {
        Of::Take => serde_json::from_value::<Take>(body.clone()).is_ok(),
        Of::Beat => serde_json::from_value::<Beat>(body.clone()).is_ok(),
        Of::Settle => serde_json::from_value::<Settle>(body.clone()).is_ok(),
    }
}

/// Returns what the validator says that the definition of the body of `call` in the worker's published schema expected of `body`, where it refuses it.
fn expected_by_the_schema(call: Of, body: &Value) -> Option<String> {
    let definition = match call {
        Of::Take => "/$defs/Take",
        Of::Beat => "/$defs/Beat",
        Of::Settle => "/$defs/Settle",
    };
    let validator = Validator::new(&worker_schema())
        .unwrap()
        .at(&definition.parse().unwrap())
        .unwrap();
    (validator.unmet(body).first()).map(validator::Unmet::expectation)
}

/// Returns the reply to `body` of `call` by a server with no run, the call answered at once.
async fn replied(call: Of, body: &Value) -> crate::Replied {
    let server = Server::new().await;
    match call {
        Of::Take => server.take(body).await,
        Of::Beat => server.beat(body).await,
        Of::Settle => server.settle(body).await,
    }
}

/// Returns `call`'s [`Of::whole`] body, with `member` written as `value`, or taken out where `value` is none.
fn with(call: Of, member: &str, value: Option<Value>) -> Value {
    let mut body = call.whole();
    let object = body.as_object_mut().unwrap();
    match value {
        Some(value) => {
            object.insert(member.to_owned(), value);
        }
        None => {
            object.remove(member);
        }
    }
    body
}

/// A body that states a protocol's version from 2 to 4,294,967,295 is `version_unspoken`, with the versions that this build speaks, whatever else it holds: its protocol is judged before anything else of it (API §3, step 5). One that states 1, written with a zero fraction, is read as 1.
///
/// Scenario: each of the three calls is replied to with a body that holds `protocol` alone, of 2; its whole body with `protocol` of 2.0, and of 4,294,967,295 beside a member that the call does not take; and its whole body with `protocol` of 1.0.
///
/// Expected behavior:
/// - each of the first three is `version_unspoken`, with status 400 and `speaks: [1]`;
/// - the last is replied to with status 200.
#[test]
fn a_body_that_states_another_protocol_is_version_unspoken_whatever_else_it_holds() {
    on_one_thread(async {
        for call in Of::ALL {
            let mut past = with(call, "protocol", Some(json!(4_294_967_295_u32)));
            past["x"] = json!(1);
            for body in [
                json!({"protocol": 2}),
                with(call, "protocol", Some(json!(2.0))),
                past,
            ] {
                let reply = replied(call, &body).await;
                let shown = format!("{call:?} {body}");
                assert_eq!(reply.status, 400, "{shown}");
                assert_eq!(
                    reply.problem(),
                    ("version_unspoken".to_owned(), json!({"speaks": [1]})),
                    "{shown}"
                );
            }
            let one = with(call, "protocol", Some(json!(1.0)));
            assert_eq!(replied(call, &one).await.status, 200, "{call:?}");
        }
    });
}

/// Each body that a reader refuses, as a change of its call's whole body: its call, the member and what it is written as, or none where it is taken out, and where it is refused with the kind found there.
fn refused() -> Vec<(Of, &'static str, Option<Value>, &'static str, &'static str)> {
    vec![
        (Of::Take, "protocol", None, "/protocol", "missing"),
        (
            Of::Take,
            "protocol",
            Some(json!("1")),
            "/protocol",
            "string",
        ),
        (
            Of::Take,
            "protocol",
            Some(json!(4_294_967_296_u64)),
            "/protocol",
            "number",
        ),
        (Of::Take, "protocol", Some(json!(0)), "/protocol", "number"),
        (
            Of::Take,
            "protocol",
            Some(json!(1.5)),
            "/protocol",
            "number",
        ),
        (Of::Beat, "protocol", Some(json!(0)), "/protocol", "number"),
        (
            Of::Beat,
            "protocol",
            Some(json!(1.5)),
            "/protocol",
            "number",
        ),
        (Of::Settle, "protocol", Some(json!(0)), "", "object"),
        (Of::Settle, "protocol", Some(json!(1.5)), "", "object"),
        (Of::Take, "name", None, "/name", "missing"),
        (Of::Take, "x", Some(json!(1)), "/x", "number"),
        (Of::Take, "kinds", Some(json!([])), "/kinds", "array"),
        (Of::Take, "max_jobs", Some(json!(0)), "/max_jobs", "number"),
        (
            Of::Take,
            "max_jobs",
            Some(json!(101)),
            "/max_jobs",
            "number",
        ),
        (
            Of::Take,
            "wait_seconds",
            Some(json!(61)),
            "/wait_seconds",
            "number",
        ),
        (Of::Beat, "key", None, "/key", "missing"),
        (Of::Beat, "key", Some(json!(7)), "/key", "number"),
        (Of::Beat, "attempt", Some(json!(0)), "/attempt", "number"),
        (
            Of::Beat,
            "attempt",
            Some(json!(4_294_967_296_u64)),
            "/attempt",
            "number",
        ),
        (Of::Beat, "x", Some(json!(1)), "/x", "number"),
        (
            Of::Settle,
            "failure",
            Some(json!({"type": "shop.busy", "message": "closed", "retryable": true})),
            "",
            "object",
        ),
        (Of::Settle, "result", None, "", "object"),
        (Of::Settle, "attempt", Some(json!(0)), "", "object"),
    ]
}

/// Every body that the formats' reader of `take`, `beat` or `settle` refuses is refused first, `malformed` at its place with what was found there, by the worker's published schema, in the validator's words.
///
/// Scenario: for each refusal that `refused` lists, its call's whole body changed so: of a `take`, no `protocol`, or one written as a text or past 32 bits; of each call, a `protocol` of 0 and of 1.5, which state no version that the build tells apart; no `name`; a member that the call does not take; `kinds` that name none; `max_jobs` of 0 and of 101; and `wait_seconds` of 61; of a `beat`, no `key`, or one that is a number; an `attempt` of 0 and past 4,294,967,295; and a member that the call does not take; of a `settle`, both a `result` and a `failure`, neither, and an `attempt` of 0. Each is replied to by a server.
///
/// Expected behavior:
/// - the reader refuses each;
/// - each is `malformed`, with status 400, at the place and with the kind found that the list says, a `settle` at the whole body, which its schema takes as one of two objects;
/// - its `expected` is the validator's of the call's definition in the worker's published schema.
#[test]
fn every_body_that_the_schema_refuses_is_malformed_at_its_place() {
    on_one_thread(async {
        for (call, member, value, at, found) in refused() {
            let body = with(call, member, value);
            let shown = format!("{call:?} {body}");
            assert!(!is_read(call, &body), "{shown}");
            let expected = expected_by_the_schema(call, &body);
            assert!(expected.is_some(), "{shown}");

            let reply = replied(call, &body).await;
            assert_eq!(reply.status, 400, "{shown}");
            assert_eq!(
                reply.problem(),
                (
                    "malformed".to_owned(),
                    json!({"at": at, "expected": expected, "found": found})
                ),
                "{shown}"
            );
        }
    });
}

/// Each of the three calls needs the permission `work` (API §7.1): a request whose principal's role does not hold it is `forbidden` before the call reads its body, and a worker's is answered.
///
/// Scenario: a client sends each call's whole body in `shop` with the listed credential of a viewer, who holds `read` and not `work`, and then of a worker, who holds `work` and not `read`.
///
/// Expected behavior:
/// - the viewer's is `forbidden`, with status 403, the permission `work` and the role `viewer`;
/// - the worker's is replied to with status 200.
#[test]
fn each_call_needs_the_permission_work() {
    on_one_thread(async {
        let server = Server::new().await;
        for call in Of::ALL {
            let body = call.whole().to_string();
            let viewer = sent(&server, call.name(), Role::Viewer, &body).await;
            assert_eq!(viewer.status, 403, "{call:?}");
            assert_eq!(
                viewer.problem(),
                (
                    "forbidden".to_owned(),
                    json!({"permission": "work", "role": "viewer"})
                ),
                "{call:?}"
            );

            let worker = sent(&server, call.name(), Role::Worker, &body).await;
            assert_eq!(worker.status, 200, "{call:?} {}", worker.json());
        }
    });
}
