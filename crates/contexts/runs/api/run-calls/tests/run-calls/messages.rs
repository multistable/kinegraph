// SPDX-License-Identifier: Apache-2.0
//! What `message` replies (API §4, §7.1; foundations §2.5): each verdict as JSON with status 200, the message handed to the runner as the principal that asked sent it; `not_found`, `unavailable` and `internal_error`; and the two bounds of a message, its id's 128 characters and its payload's, a value's bound (bounds §1), past each of which the body is `malformed`.

use access::{Role, Space};
use at_once::at_once;
use graphs::Name;
use kinegraph_runner::NotAnswered;
use kinegraph_runs::{
    ArrivalId, Found, Message, MessageBody, MessageFor, MessageReply, Pointer, RunId, Sender,
    Violation,
};
use output::message_schema;
use principals::{Principal, Spaces};
use serde_json::{Value, json};

use crate::replied::first_unmet;
use crate::{Replied, Server, keeping_deployments, keeping_runs, replied, sent, shop};

/// Returns the body of a message `m-1` to `run` for the receive `paid`, which carries `payload`.
fn to(run: &str, payload: &Value) -> Value {
    json!({"run": run, "id": "m-1", "receive": "paid", "payload": payload})
}

/// A message is replied to with its verdict as JSON with status 200, its violation beside `violated` alone, and the runner is handed it as the principal that asked sent it.
///
/// Scenario: in `shop`, `orders` is started; the runner is told one answer at a time, each of the seven verdicts, `violated` with a violation at `/cents`; and after each a client sends `message` with the id `m-1`, for `paid`, that carries `{"cents": 5}`, by the listed credential `ci-bot`.
///
/// Expected behavior:
/// - each reply has status 200 and is `application/json`, and holds the verdict by its name, and nothing else but the violation beside `violated`;
/// - the runner was handed one message each time, of the run in `shop`, with the id, the receive and the payload, sent by `listed:ci-bot`.
#[test]
fn a_message_is_replied_to_with_its_verdict_and_handed_on_as_its_principal_sent_it() {
    let server = Server {
        principal: Principal::listed("ci-bot", Role::Operator, Spaces::One(shop())),
        ..Server::shop(1)
    };
    let run = server.started();
    let violation = Violation {
        at: Pointer::root().key("cents"),
        expected: "text".to_owned(),
        found: Found::Number,
    };
    let violated = json!({"at": "/cents", "expected": "text", "found": "number"});
    let verdicts = [
        (MessageReply::RunEnded, json!({"verdict": "run_ended"})),
        (MessageReply::NoReceive, json!({"verdict": "no_receive"})),
        (
            MessageReply::Violated { violation },
            json!({"verdict": "violated", "violation": violated}),
        ),
        (MessageReply::Duplicate, json!({"verdict": "duplicate"})),
        (MessageReply::Taken, json!({"verdict": "taken"})),
        (MessageReply::Full, json!({"verdict": "full"})),
        (MessageReply::Admitted, json!({"verdict": "admitted"})),
    ];
    let body = to(&run, &json!({"cents": 5}));
    for (answer, written) in verdicts {
        server.runner.told(Ok(answer));
        let reply = server.message(&body);

        assert_eq!(reply.status, 200, "{written}");
        assert_eq!(reply.headers["content-type"], "application/json");
        assert_eq!(reply.json(), written);
        let message = Message {
            id: ArrivalId("m-1".to_owned()),
            r#for: MessageFor::Receive(Name("paid".to_owned())),
            payload: json!({"cents": 5}),
            sender: Sender::Principal("listed:ci-bot".to_owned()),
        };
        assert_eq!(
            server.runner.handed(),
            [(shop(), RunId(run.clone()), message)],
            "{written}"
        );
    }
}

/// Holds that `reply` is the problem `reason` with `status`, no details and no `Retry-After`.
fn problem(reply: &Replied, status: u16, reason: &str) {
    assert_eq!(reply.status, status, "{reason}");
    assert_eq!(reply.problem(), (reason.to_owned(), json!({})));
    assert_eq!(reply.headers.get("retry-after"), None, "{reason}");
}

/// A message that is given no verdict is a problem: `not_found` where its run is not in the space, another space's among them; `unavailable`, with no `Retry-After`, where what keeps the runs or the runner did not serve it; and `internal_error` where what either holds cannot be read back.
///
/// Scenario: a message is sent to a run that was never started; to a run of `shop` in the space `depot`; to a run of a server whose runner answers that it did not serve it, and that it cannot read it; and to servers whose runs' adapter is unavailable and unreadable at every call.
///
/// Expected behavior:
/// - the first two are `not_found` with status 404, and the runner is handed neither;
/// - the unavailable are `unavailable` with status 503 and no `Retry-After`, and the unreadable `internal_error` with status 500.
#[test]
fn a_message_with_no_verdict_is_not_found_unavailable_or_internal_error() {
    let server = Server::shop(1);
    let run = server.started();
    let depot: Space = "depot".parse().unwrap();
    let body = to(&run, &Value::Null);
    let elsewhere = server.answer_message(&depot, body.as_object().unwrap());
    problem(&replied(at_once(elsewhere).unwrap()), 404, "not_found");
    let never = to("never-started", &Value::Null);
    problem(&server.message(&never), 404, "not_found");
    assert_eq!(server.runner.handed(), []);

    for (answer, status, reason) in [
        (NotAnswered::Unavailable, 503, "unavailable"),
        (NotAnswered::Unreadable, 500, "internal_error"),
    ] {
        server.runner.told(Err(answer));
        problem(&server.message(&body), status, reason);
    }
    for (fault, status, reason) in [
        (keeping_runs::Fault::Unavailable, 503, "unavailable"),
        (keeping_runs::Fault::Unreadable, 500, "internal_error"),
    ] {
        let faulty = Server::over(
            keeping_runs::Keeping::with(fault),
            keeping_deployments::Keeping::default(),
            1,
        );
        problem(&faulty.message(&body), status, reason);
    }
}

/// A message's id holds 1 to 128 characters, counted as Unicode code points, and one that holds more is `malformed` at `/id`, which the body's own type refuses too.
///
/// Scenario: in `shop`, `orders` is started, and its run is sent a message whose id is 128 characters, each of which UTF-8 writes in four bytes, and one whose id is one character more; each body is read by the formats' reader too.
///
/// Expected behavior:
/// - of the first, the reader reads the body, the schema passes it, and the message is handed to the runner with its id and replied to as the runner answers, `admitted`;
/// - of the second, the reader refuses the body, and it is `malformed` with status 400 at `/id`, in the validator's words of the call's published schema, finding text, and the runner is handed nothing.
#[test]
fn a_message_s_id_past_128_characters_is_malformed() {
    let server = Server::shop(1);
    let run = server.started();
    let with_id = |characters: usize| {
        let mut body = to(&run, &Value::Null);
        body["id"] = json!("\u{1d11e}".repeat(characters));
        body
    };
    let refused_by_the_schema =
        |body: &Value| first_unmet(&message_schema(), "/$defs/MessageBody", body);
    let is_read = |body: &Value| serde_json::from_value::<MessageBody>(body.clone()).is_ok();

    let at = with_id(128);
    assert!(is_read(&at));
    assert_eq!(refused_by_the_schema(&at), None);
    assert_eq!(server.message(&at).json(), json!({"verdict": "admitted"}));
    let handed = server.runner.handed();
    assert_eq!(handed.len(), 1);
    assert_eq!(json!(handed[0].2.id), at["id"]);

    let past = with_id(129);
    assert!(!is_read(&past));
    let (place, expected, found) = refused_by_the_schema(&past).unwrap();
    assert_eq!((place.as_str(), found.as_str()), ("/id", "string"));
    let reply = server.message(&past);
    assert_eq!(reply.status, 400);
    assert_eq!(
        reply.problem(),
        (
            "malformed".to_owned(),
            json!({"at": "/id", "expected": expected, "found": "string"})
        )
    );
    assert_eq!(server.runner.handed(), []);
}

/// A payload past a value's bound is `malformed` at `/payload`, whatever run the message names, since the body is judged first (API §3): no run is looked up for it, and the runner is handed nothing. One at the bound is handed to the runner.
///
/// Scenario: in `shop`, `orders` is started; a client sends its run a message whose payload is a text of two-byte letters that JSON writes in 1,048,576 bytes, and one whose payload is a list that nests 128 deep. Then the same two, each one past its bound, a byte longer and a level deeper, are sent to the run, to a run that was never started, and to a server whose runs' adapter is unavailable at every call.
///
/// Expected behavior:
/// - each at the bound is replied to as the runner answers, `admitted`, and the runner is handed it;
/// - each past it is `malformed` with status 400 at `/payload`, by all three: the longer expecting "a value of at most 1048576 bytes, written in its canonical form", found `string`, and the deeper "a value that nests no deeper than 128", found `array`;
/// - the runner is handed none of those.
#[test]
fn a_payload_past_a_value_s_bound_is_malformed_and_no_run_is_looked_up() {
    let server = Server::shop(1);
    let run = server.started();
    let unserved = Server::over(
        keeping_runs::Keeping::with(keeping_runs::Fault::Unavailable),
        keeping_deployments::Keeping::default(),
        1,
    );
    let text = "\u{e9}".repeat((1_048_576 - 2) / 2);
    let nested = |depth: usize| (1..depth).fold(json!([]), |inner, _| json!([inner]));
    let send = |server: &Server, run: &str, payload: &Value| {
        sent(
            server,
            "/v1/spaces/shop/runs/message",
            &to(run, payload).to_string(),
        )
    };

    for payload in [json!(text), nested(128)] {
        let reply = send(&server, &run, &payload);
        assert_eq!(reply.json(), json!({"verdict": "admitted"}));
        let handed = server.runner.handed();
        assert_eq!(handed.len(), 1);
        assert_eq!(handed[0].2.payload, payload);
    }
    for (payload, expected, found) in [
        (
            json!(format!("{text}a")),
            "a value of at most 1048576 bytes, written in its canonical form",
            "string",
        ),
        (
            nested(129),
            "a value that nests no deeper than 128",
            "array",
        ),
    ] {
        for (server, run) in [
            (&server, run.as_str()),
            (&server, "never-started"),
            (&unserved, "never-started"),
        ] {
            let reply = send(server, run, &payload);
            assert_eq!(reply.status, 400, "{run}: {found}");
            assert_eq!(
                reply.problem(),
                (
                    "malformed".to_owned(),
                    json!({"at": "/payload", "expected": expected, "found": found})
                )
            );
            assert_eq!(server.runner.handed(), [], "{run}: {found}");
        }
    }
}
