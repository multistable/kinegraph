// SPDX-License-Identifier: Apache-2.0
//! How the test server of `desk.rs` judges what it is asked and what it answers, and when it writes a reply that it holds; the twin of the Python package's `test_server_desk.py`.
//!
//! A test whose server found a fault fails as the server is dropped; these tests stop it by hand and read the faults that it would fail with.

use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use kinegraph_sdk::Server;
use serde_json::{Value, json};

use super::beat;
use crate::aids::desk::{Desk, answered, go_on, problem};
use crate::aids::given::{beat_body, told};

/// Returns the status line with which the test server answers a body posted at a run call's name.
fn posted(desk: &Desk, name: &str, body: &Value) -> String {
    posted_at(&desk.address, name, body)
}

/// Returns the status line with which the test server at the address given answers a body posted at a run call's name.
fn posted_at(address: &str, name: &str, body: &Value) -> String {
    let at = address.trim_start_matches("http://");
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

/// The longest that a test here waits for the test server to be asked, or to stop: far longer than either takes, and less than the server's longest hold.
const WITHIN: Duration = Duration::from_secs(5);

/// Returns the instant now.
fn now() -> Instant {
    #[expect(
        clippy::disallowed_methods,
        reason = "a test of the test server's holds compares when a reply came back with when the server was asked, or stopped"
    )]
    Instant::now()
}

/// Asks the test server a beat on a thread of its own, which gives the status line of the reply and when it was read.
fn asked_aside(desk: &Desk) -> JoinHandle<(String, Instant)> {
    let address = desk.address.clone();
    thread::spawn(move || {
        let status = posted_at(&address, "beat", &beat_body());
        (status, now())
    })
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

/// A reply held for a call is written once the server has been asked that call as many times as the reply waits for.
///
/// Scenario: the test server's first reply to `beat` is held for a second `beat`; a beat is asked on a thread of its own, and once the server holds its reply, a second.
///
/// Expected behavior:
/// - the first beat is answered only once the second was asked, and both are answered `200`;
/// - the server finds no fault.
#[test]
fn the_test_server_writes_a_reply_held_for_a_call_once_the_call_was_asked_as_often_as_it_waits_for()
{
    let desk = Desk::serving(None);
    desk.reply_to("beat", go_on().after("beat", 2));
    desk.reply_to("beat", go_on());

    let first = asked_aside(&desk);
    assert!(desk.awaited_holds(1, WITHIN), "the first beat was not held");
    let second = posted(&desk, "beat", &beat_body());

    let (status, answered) = first.join().unwrap();
    let asked = desk.asked();
    let faults = desk.stopped();
    assert_eq!(
        (status.as_str(), second.as_str()),
        ("HTTP/1.1 200 OK", "HTTP/1.1 200 OK")
    );
    assert!(
        answered >= asked[1].at,
        "the first beat was answered before the second was asked"
    );
    assert_eq!(faults, Vec::<String>::new());
}

/// A reply held for the stop, and one held for a call that is not asked as often as it waits for, are written as the server stops, with no fault.
///
/// Scenario: the test server holds its first reply to `beat` for its stop, and its second for nine beats; two beats are asked, each on a thread of its own, and the server is stopped once it holds both replies.
///
/// Expected behavior:
/// - both beats are answered `200`, once the stop began;
/// - the stop takes less than half of the longest hold, which a held reply that the stop does not wake would wait out;
/// - the server finds no fault.
#[test]
fn the_test_server_writes_the_replies_that_it_holds_as_it_stops() {
    let desk = Desk::serving(None);
    desk.reply_to("beat", go_on().held());
    desk.reply_to("beat", go_on().after("beat", 9));

    let asked = [asked_aside(&desk), asked_aside(&desk)];
    assert!(
        desk.awaited_holds(2, WITHIN),
        "the two replies were not held"
    );
    let half = desk.longest_hold() / 2;
    let began = now();
    let faults = desk.stopped();
    let took = began.elapsed();

    let answered = asked.map(|one| one.join().unwrap());
    assert!(
        (answered.iter()).all(|(status, at)| status == "HTTP/1.1 200 OK" && *at >= began),
        "{answered:?}"
    );
    assert!(took < half, "the stop took {took:?}");
    assert_eq!(faults, Vec::<String>::new());
}

/// A reply held past the server's longest hold is written, and the server fails its test.
///
/// Scenario: the test server's longest hold is a tenth of a second; it holds its reply to `beat` for its stop, or for nine beats, and is asked one beat, which is answered before the server is stopped.
///
/// Expected behavior:
/// - the beat is answered `200`, no earlier than the longest hold after it was asked;
/// - the server fails its test, saying what the reply was held for.
#[test]
fn the_test_server_fails_its_test_with_a_reply_held_past_its_longest_hold() {
    let rows = [
        (
            go_on().held(),
            "the reply to `beat` was held for the server's stop, which did not come",
        ),
        (
            go_on().after("beat", 9),
            "the reply to `beat` was held for `beat` asked 9 times, and it was asked 1",
        ),
    ];
    let longest = Duration::from_millis(100);
    for (held, said) in rows {
        let desk = Desk::serving(None);
        desk.holding_at_most(longest);
        desk.reply_to("beat", held);

        let (status, answered) = asked_aside(&desk).join().unwrap();

        let asked = desk.asked()[0].at;
        let faults = desk.stopped();
        assert_eq!(status, "HTTP/1.1 200 OK", "{said}");
        assert!(
            answered >= asked + longest,
            "{said}: answered {:?} after it was asked",
            answered - asked
        );
        assert_eq!(faults, [said], "{said}");
    }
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

/// A call that its test gave no reply for is dropped, and fails the test.
///
/// Scenario: the test server is given no reply, and is asked a beat.
///
/// Expected behavior:
/// - the connection is closed with nothing written;
/// - the test server fails its test, saying that the beat was asked and no reply was given.
#[test]
fn the_test_server_fails_its_test_when_a_call_is_given_no_reply() {
    let desk = Desk::serving(None);

    let status = posted(&desk, "beat", &beat_body());

    let faults = desk.stopped();
    assert_eq!(status, "");
    assert_eq!(faults, ["`beat` was asked, and no reply was given"]);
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
