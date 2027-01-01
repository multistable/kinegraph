// SPDX-License-Identifier: Apache-2.0
//! What `message` replies (API §4, §7.1; foundations §2.5): each verdict as JSON with status 200, the message handed to the runner as the principal that asked sent it; `not_found`, `unavailable` and `internal_error`; and a payload past a value's bound, which is answered by a verdict and is no fault of the body (bounds §1).

use access::{Role, Space};
use at_once::at_once;
use graphs::Name;
use kinegraph_runner::NotAnswered;
use kinegraph_runs::{
    ArrivalId, Found, Message, MessageFor, MessageReply, Pointer, RunId, Sender, Violation,
};
use principals::{Principal, Spaces};
use serde_json::{Value, json};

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

/// A payload past a value's bound is answered by its verdict, and the body that carries it is not malformed; one at the bound is handed to the runner.
///
/// Scenario: in `shop`, `orders` is started, whose graph has no receive; a client sends it a message whose payload is a text that JSON writes in 1,048,576 bytes, and one whose payload is a byte more.
///
/// Expected behavior:
/// - the first is handed to the runner, and replied to as the runner answers, `admitted`;
/// - the second is `no_receive` with status 200, and the runner is handed nothing.
#[test]
fn a_payload_past_a_value_s_bound_is_answered_by_its_verdict_and_handed_to_no_runner() {
    let server = Server::shop(1);
    let run = server.started();
    for (letters, verdict, handed) in [(1_048_574, "admitted", 1), (1_048_575, "no_receive", 0)] {
        let body = to(&run, &json!("a".repeat(letters))).to_string();
        let reply = sent(&server, "/v1/spaces/shop/runs/message", &body);

        let verdict = json!({"verdict": verdict});
        assert_eq!((reply.status, reply.json()), (200, verdict));
        assert_eq!(server.runner.handed().len(), handed, "{letters}");
    }
}
