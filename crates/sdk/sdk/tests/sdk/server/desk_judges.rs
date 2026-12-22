// SPDX-License-Identifier: Apache-2.0
//! How the test server of `desk.rs` judges what it is asked and what it answers; the twin of the last tests of the Python package's `test_server.py`.
//!
//! A test whose server found a fault fails as the server is dropped; these tests stop it by hand and read the faults that it would fail with.

use std::io::{Read as _, Write as _};
use std::net::TcpStream;

use kinegraph_sdk::Server;
use serde_json::{Value, json};

use super::beat;
use crate::aids::desk::{Desk, answered, go_on, problem};
use crate::aids::given::told;

/// Returns the status line with which the test server answers a body posted at a run call's name.
fn posted(desk: &Desk, name: &str, body: &Value) -> String {
    let at = desk.address.trim_start_matches("http://");
    let mut stream = TcpStream::connect(at).unwrap();
    let sent = body.to_string();
    write!(
        stream,
        "POST /v1/runs/{name} HTTP/1.1\r\nHost: {at}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{sent}",
        sent.len()
    )
    .unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).unwrap();
    reply.lines().next().unwrap_or("").to_owned()
}

/// Returns whether a fault that a text holds is among the faults.
fn among(faults: &[String], said: &str) -> bool {
    faults.iter().any(|fault| fault.contains(said))
}

/// A reply that a test scripts out of the schema, not served unjudged, fails the test.
///
/// Scenario: the test server answers a beat with a verdict that is none, and is stopped.
///
/// Expected behavior:
/// - it fails its test, naming the call and the pointer of the fault.
#[test]
fn the_test_server_fails_its_test_with_a_reply_out_of_the_schema() {
    let desk = Desk::serving(None);
    desk.reply(answered(200, &json!({"verdict": "maybe"}), &[]));

    let _ = beat(
        &Server::told(Some(&desk.address), Some("shop"), &told(&[])).unwrap(),
        0,
    );

    let faults = desk.stopped();
    assert!(
        among(&faults, "the reply to `beat` does not pass at `/verdict`"),
        "{faults:?}"
    );
}

/// A body that the test server is asked out of its call's schema fails the test.
///
/// Scenario: the test server is asked a beat whose body holds no key, and answers it `go_on`.
///
/// Expected behavior:
/// - the call is answered as scripted;
/// - the test server fails its test, naming the call, the place of the fault and what is missing there.
#[test]
fn the_test_server_fails_its_test_with_a_body_out_of_the_schema() {
    let desk = Desk::serving(None);
    desk.reply(go_on());

    let status = posted(&desk, "beat", &json!({"protocol": 1, "attempt": 1}));

    let faults = desk.stopped();
    assert_eq!(status, "HTTP/1.1 200 OK");
    assert!(
        among(
            &faults,
            "the body of `beat` does not pass at the root: \"key\""
        ),
        "{faults:?}"
    );
}

/// A refusal is judged as a problem by its status, as a worker's client reads it.
///
/// Scenario: the test server refuses a beat as `forbidden` with no permission in its details, sent with no `Content-Type` and with one that is not the problem's exactly, and is stopped.
///
/// Expected behavior:
/// - it fails its test, naming the call and the place of the fault.
#[test]
fn the_test_server_judges_a_refusal_as_a_problem_whatever_its_content_type() {
    let mut whole = problem(403, "refused", "forbidden", &json!({"permission": "work"})).unwrap();
    whole["details"] = json!({});
    for headers in [
        &[][..],
        &[("Content-Type", "application/problem+json; charset=utf-8")],
    ] {
        let desk = Desk::serving(None);
        desk.reply(answered(403, &whole, headers));

        let _ = beat(
            &Server::told(Some(&desk.address), Some("shop"), &told(&[])).unwrap(),
            0,
        );

        let faults = desk.stopped();
        assert!(
            among(&faults, "the reply to `beat` does not pass at `/details`"),
            "{faults:?}"
        );
    }
}

/// A call that the worker calls' schema does not name fails the test.
///
/// Scenario: the test server is asked a JSON body at the address of `nothing`, and answers it.
///
/// Expected behavior:
/// - the call is answered as scripted;
/// - the test server fails its test, naming the call that is none.
#[test]
fn the_test_server_fails_its_test_when_asked_no_call() {
    let desk = Desk::serving(None);
    desk.reply(go_on());

    let status = posted(
        &desk,
        "nothing",
        &json!({"protocol": 1, "key": "k1", "attempt": 1}),
    );

    let faults = desk.stopped();
    assert_eq!(status, "HTTP/1.1 200 OK");
    assert!(
        among(&faults, "`nothing` is no call of `worker.v1.json`"),
        "{faults:?}"
    );
}

/// A call whose definitions the schema does not hold fails the test, as nothing is judged.
///
/// Scenario: the test server judges a beat by definitions that `worker.v1.json` does not hold, and answers it `go_on`.
///
/// Expected behavior:
/// - the call is answered as scripted;
/// - the test server fails its test, saying that neither the body nor the reply could be judged.
#[test]
fn the_test_server_fails_its_test_when_it_cannot_judge() {
    let desk = Desk::serving_by(None, &[("beat", "Missing", "Missing")]);
    desk.reply(go_on());

    let answer = beat(
        &Server::told(Some(&desk.address), Some("shop"), &told(&[])).unwrap(),
        0,
    );

    let faults = desk.stopped();
    assert!(answer.is_ok(), "{answer:?}");
    assert!(
        among(&faults, "the body of `beat` could not be judged"),
        "{faults:?}"
    );
    assert!(
        among(&faults, "the reply to `beat` could not be judged"),
        "{faults:?}"
    );
}

/// A test cannot build a problem that `problem.v1.json` refuses.
///
/// Scenario: a test builds a refusal as `deployment_refused` with none of its details.
///
/// Expected behavior:
/// - the building is refused at once, naming the reason and the place of the fault.
#[test]
fn a_problem_that_its_schema_refuses_is_refused_as_it_is_built() {
    let refused = problem(422, "refused", "deployment_refused", &json!({})).unwrap_err();

    assert!(
        refused.contains("a problem of `deployment_refused` does not pass at `/details`"),
        "{refused}"
    );
}
