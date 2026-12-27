// SPDX-License-Identifier: Apache-2.0
//! A leaf's call, made once to the library's test server, and what it is answered: the reply as JSON, a server's problem carried whole, or the program's own reason by command line §5's word for why, a reply that does not come and a server that is not verified among them. The calls are the worker's `take`, which the test server judges by its schema.

use std::net::TcpListener;

use kinegraph_cli_client::{Fault, Met, reasons};
use output::{
    Context, LeafError, ProgramReason, ProgramRefusal, Reason, ReplyUnread, ServerUnreachable,
    ServerUnverified, UnreachableWhy,
};
use serde_json::{Map, Value, json};

use crate::aids::desk::{Desk, PROBLEM, answered, raw, unavailable};
use crate::aids::given::{Folder, certified};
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

/// A reply is waited for the time that a call asks the server to hold it, and 60 seconds more, and none that comes in that time is `no_reply`.
///
/// Scenario: with the clock stopped so that time passes only while the client waits, a take that asks a hold of 1 second, and one that asks none, are asked of a server that takes their connections and never answers.
///
/// Expected behavior:
/// - each is `server_unreachable`, `no_reply`, naming the server, after 61 seconds of the stopped clock and after 60.
#[test]
fn a_reply_is_waited_for_beyond_the_hold_and_no_longer() {
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", silent.local_addr().unwrap());
    let client = client(&address, "shop", &told(&[]));

    let waited = [1, 0].map(|hold| {
        let stopped = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .start_paused(true)
            .build()
            .unwrap();
        stopped.block_on(async {
            let started = tokio::time::Instant::now();
            let met = client.call(Context::Runs, "take", &take(), hold).await;
            (started.elapsed().as_secs(), met.map_err(|met| *met))
        })
    });

    let no_reply = Err(Met::Program(ProgramRefusal::ServerUnreachable(
        ServerUnreachable {
            server: address,
            why: UnreachableWhy::NoReply,
        },
    )));
    assert_eq!(waited, [(61, no_reply.clone()), (60, no_reply)]);
}

/// A server over TLS whose certificate this machine's certificates do not verify is `server_unverified`, and is asked nothing; with `SSL_CERT_FILE` naming its certificate, it is answered.
///
/// Scenario: a server over TLS is asked a take with the machine's certificates, then with `SSL_CERT_FILE` naming its certificate.
///
/// Expected behavior:
/// - the first is `server_unverified`, naming the server, and the server is asked nothing;
/// - the second is answered.
#[tokio::test]
async fn an_https_server_that_is_not_verified_is_asked_nothing() {
    let folder = Folder::new();
    let (tls, certificate) = certified(&folder, "IP:127.0.0.1");
    let desk = Desk::serving(Some(tls));
    desk.reply(answered(200, &json!({"jobs": []}), &[]));
    let trusting = told(&[("SSL_CERT_FILE", certificate.to_str().unwrap())]);

    let unverified = client(&desk.address, "shop", &told(&[]))
        .call(Context::Runs, "take", &take(), 0)
        .await;
    let asked_before = desk.asked().len();
    let verified = client(&desk.address, "shop", &trusting)
        .call(Context::Runs, "take", &take(), 0)
        .await;

    assert_eq!(
        unverified.map_err(|met| *met),
        Err(Met::Program(ProgramRefusal::ServerUnverified(
            ServerUnverified {
                server: desk.address.clone(),
            }
        )))
    );
    assert_eq!(asked_before, 0);
    assert_eq!(
        verified,
        Ok(json!({"jobs": []}).as_object().unwrap().clone())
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

/// A runtime that the system does not give is said by the kind of the system's error alone, never by its words.
///
/// Scenario: the system refuses a runtime with an error of the kind `Other`, whose words are "words of the system".
///
/// Expected behavior:
/// - the fault says that no runtime runs the leaf, and `other`.
#[test]
fn a_runtime_that_the_system_does_not_give_is_said_by_its_kind() {
    let error = std::io::Error::other("words of the system");

    let said = Fault::Runtime(error).to_string();

    assert_eq!(said, "no runtime runs the leaf: other");
}
