// SPDX-License-Identifier: Apache-2.0
//! A leaf's call, made once to the library's test server, and what it is answered: the reply as JSON, a server's problem carried whole, or the program's own reason by command line §5's word for why. The calls are the worker's `take`, which the test server judges by its schema.

use std::net::TcpListener;

use kinegraph_cli_client::{Met, reasons};
use output::{
    Context, LeafError, ProgramReason, ProgramRefusal, Reason, ReplyUnread, ServerUnreachable,
    UnreachableWhy,
};
use serde_json::{Map, Value, json};

use crate::aids::desk::{Desk, PROBLEM, answered, raw, unavailable};
use crate::aids::{client, told};

/// Returns the body of a `take`, as the test server's schema takes it.
fn take() -> Map<String, Value> {
    let body = json!({"protocol": 1, "name": "host", "build": "", "kinds": ["shop.order@1"], "max_jobs": 1, "wait_seconds": 60});
    body.as_object().unwrap().clone()
}

/// A call is one `POST` of its body at its context's and its name's address in the space, and is answered with the reply as JSON.
///
/// Scenario: a leaf in the space `shop-2_a`, with a credential, takes, and is answered with a reply that holds a member that no schema states.
///
/// Expected behavior:
/// - the reply is the object as it came, the member that no schema states among it;
/// - the call is asked once, at `/v1/spaces/shop-2_a/runs/take`, with the body, the credential as a bearer's, and no `Origin` header.
#[tokio::test]
async fn a_call_is_one_post_of_its_body_answered_with_its_reply_as_json() {
    let desk = Desk::serving(None);
    let reply = json!({"jobs": [], "later": {"kept": true}});
    desk.reply(answered(200, &reply, &[]).unjudged());
    let client = client(
        &desk.address,
        "shop-2_a",
        &told(&[("KINEGRAPH_CREDENTIAL", "s3cr3t")]),
    );

    let answered = client.call(Context::Runs, "take", &take(), 0).await;

    assert_eq!(answered, Ok(reply.as_object().unwrap().clone()));
    let asked = desk.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].path, "/v1/spaces/shop-2_a/runs/take");
    assert_eq!(asked[0].body, Value::Object(take()));
    assert_eq!(
        asked[0].headers.get("authorization").map(String::as_str),
        Some("Bearer s3cr3t")
    );
    assert_eq!(asked[0].headers.get("origin"), None);
}

/// A server's problem is carried whole, and what no problem holds is the program's own reason, by its word.
///
/// Scenario: a take is answered `unavailable` as a problem under 503; then 503 with a body that is no problem; then 400 with one; then 200 with a body that is no JSON object; then with what is not HTTP.
///
/// Expected behavior:
/// - the problem is carried whole, by its reason;
/// - 503 with no problem is `server_unreachable`, `in_front`, naming the server;
/// - 400 with no problem is `reply_unread` with the status 400, and 200 of no object with 200;
/// - what is not HTTP is `reply_unread` with no status.
#[tokio::test]
async fn a_problem_is_carried_whole_and_no_problem_is_the_programs_own_reason() {
    let desk = Desk::serving(None);
    desk.reply(answered(503, &unavailable(), &[PROBLEM]));
    desk.reply(answered(503, &json!({"busy": true}), &[]).unjudged());
    desk.reply(answered(400, &json!(["no"]), &[]).unjudged());
    desk.reply(answered(200, &json!([1]), &[]).unjudged());
    desk.reply(raw(b"no reply of HTTP's\r\n\r\n").unjudged());
    let client = client(&desk.address, "shop", &told(&[]));

    let mut met = Vec::new();
    for _ in 0..5 {
        met.push(
            *client
                .call(Context::Runs, "take", &take(), 0)
                .await
                .unwrap_err(),
        );
    }

    let Met::Problem(problem) = &met[0] else {
        panic!("{:?} is no problem", met[0]);
    };
    assert_eq!(problem.reason(), Some(Reason::Unavailable));
    let unread = |status| Met::Program(ProgramRefusal::ReplyUnread(ReplyUnread { status }));
    assert_eq!(
        met[1..],
        [
            Met::Program(ProgramRefusal::ServerUnreachable(ServerUnreachable {
                server: desk.address.clone(),
                why: UnreachableWhy::InFront,
            })),
            unread(Some(400)),
            unread(Some(200)),
            unread(None),
        ]
    );
}

/// A server that no one listens for is `server_unreachable`, `connection_failed`, and what the system said is kept nowhere.
///
/// Scenario: a take is asked of a port that no one listens on.
///
/// Expected behavior:
/// - it is `server_unreachable`, `connection_failed`, naming the server, and nothing else.
#[tokio::test]
async fn a_server_that_no_one_listens_for_is_connection_failed() {
    let port = (TcpListener::bind("127.0.0.1:0").unwrap().local_addr())
        .unwrap()
        .port();
    let address = format!("http://127.0.0.1:{port}");
    let client = client(&address, "shop", &told(&[]));

    let met = client
        .call(Context::Runs, "take", &take(), 0)
        .await
        .unwrap_err();

    assert_eq!(
        *met,
        Met::Program(ProgramRefusal::ServerUnreachable(ServerUnreachable {
            server: address,
            why: UnreachableWhy::ConnectionFailed,
        }))
    );
}

/// The reasons that a leaf that asks a server can meet are the program's own, then the leaf's, then those of any call in a space, then its call's.
///
/// Scenario: the reasons are asked with `file_unreadable` as the leaf's own and `start_refused` as its call's.
///
/// Expected behavior:
/// - the program's own come first, `unknown_option` first and `reply_unread` ninth, then `file_unreadable`;
/// - then the server's, `unauthenticated` first, and `internal_error` then `start_refused` last;
/// - `foreign_origin`, `unsupported_media_type` and `version_unspoken` are not among them.
#[test]
fn a_leafs_reasons_are_its_programs_then_its_calls() {
    let reasons = reasons(&[ProgramReason::FileUnreadable], &[Reason::StartRefused]);

    let program = LeafError::Program;
    let server = LeafError::Server;
    assert_eq!(
        reasons.first(),
        Some(&program(ProgramReason::UnknownOption))
    );
    assert_eq!(
        reasons[8..11],
        [
            program(ProgramReason::ReplyUnread),
            program(ProgramReason::FileUnreadable),
            server(Reason::Unauthenticated),
        ]
    );
    assert_eq!(
        reasons[reasons.len() - 2..],
        [server(Reason::InternalError), server(Reason::StartRefused)]
    );
    assert!(!reasons.contains(&server(Reason::ForeignOrigin)));
    assert!(!reasons.contains(&server(Reason::UnsupportedMediaType)));
    assert!(!reasons.contains(&server(Reason::VersionUnspoken)));
}
