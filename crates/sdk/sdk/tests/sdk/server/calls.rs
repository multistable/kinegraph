// SPDX-License-Identifier: Apache-2.0
//! How a call reaches its server, and what comes back; the twin of the Python package's `test_server.py`.
//!
//! The calls are made to the test server of `desk.rs`. How a server is reached, its port, the certificate and the name that verify it, is in `reached.rs`, what a worker is told in `told.rs`, how a reply is read past what it does not know in `read_past.rs`, and how the test server judges what it is asked and answers in `desk_judges.rs`.

use std::time::Duration;

use kinegraph_sdk::{Answered, Class, Refused, Server};
use runs::{BeatReplyRead, BeatVerdict, Word};
use serde_json::{Map, Value, json};

use super::beat;
use crate::aids::desk::{Desk, PROBLEM, answered, go_on, raw, unavailable};
use crate::aids::given::{CREDENTIAL_FILE, Folder, told};
use crate::aids::replies::replied;

/// A wait in seconds one past the most that 64 bits hold, which the library reads as none.
const PAST_64_BITS: &str = "18446744073709551616";

/// A wait written as the instant at which to ask again, which the library does not read.
const DATE: &str = "Mon, 21 Dec 2026 07:28:00 GMT";

/// Returns the members of an object.
fn members(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(members) => members,
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
            Map::new()
        }
    }
}

/// Returns the refusal of a call that is refused.
fn refused(called: Result<Answered<BeatReplyRead>, Refused>) -> Refused {
    called.unwrap_err()
}

/// A call posts its body at its context's and its name's address, with no `Origin` header.
///
/// Scenario: a worker in the space `a/b` beats twice, with the credential's file changed between the two, and is answered `go_on` each time.
///
/// Expected behavior:
/// - each is answered with the call's reply;
/// - each is asked at the call's address, with the space's name as one segment;
/// - each body is the beat, as JSON;
/// - each presents the credential as its file then held it, and no `Origin` header;
/// - each names the test server's host and port as its `Host`, and takes JSON or a problem back;
/// - each asks that its connection close after the reply.
#[test]
fn a_call_is_a_post_of_its_body_at_its_address_with_the_credential() {
    let folder = Folder::new();
    let held = folder.path().join("credential");
    std::fs::write(&held, "one").unwrap();
    let desk = Desk::serving(None);
    let server = Server::told(
        Some(&desk.address),
        Some("a/b"),
        &told(&[(CREDENTIAL_FILE, held.to_str().unwrap())]),
    )
    .unwrap();
    desk.reply(go_on());
    desk.reply(go_on());

    let first = beat(&server, 0);
    std::fs::write(&held, "two").unwrap();
    let second = beat(&server, 0);

    let go = Answered {
        reply: BeatReplyRead {
            verdict: Word::Known(BeatVerdict::GoOn),
        },
    };
    assert_eq!((first, second), (Ok(go.clone()), Ok(go)));
    let asked = desk.asked();
    let header = |name: &str| {
        asked
            .iter()
            .map(|one| one.headers.get(name).cloned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        asked
            .iter()
            .map(|one| one.path.as_str())
            .collect::<Vec<_>>(),
        ["/v1/spaces/a%2Fb/runs/beat"; 2]
    );
    assert_eq!(
        asked.iter().map(|one| one.body.clone()).collect::<Vec<_>>(),
        [
            json!({"protocol": 1, "key": "k1", "attempt": 1}),
            json!({"protocol": 1, "key": "k1", "attempt": 1})
        ]
    );
    assert_eq!(
        header("authorization"),
        [Some("Bearer one".to_owned()), Some("Bearer two".to_owned())]
    );
    assert_eq!(
        header("content-type"),
        [
            Some("application/json".to_owned()),
            Some("application/json".to_owned())
        ]
    );
    assert_eq!(header("origin"), [None, None]);
    let authority = desk.address.strip_prefix("http://").unwrap().to_owned();
    assert_eq!(header("host"), [Some(authority.clone()), Some(authority)]);
    let accepted = "application/json, application/problem+json".to_owned();
    assert_eq!(header("accept"), [Some(accepted.clone()), Some(accepted)]);
    assert_eq!(
        header("connection"),
        [Some("close".to_owned()), Some("close".to_owned())]
    );
}

/// A worker that has no credential sends no `Authorization` header.
///
/// Scenario: a worker told no credential beats.
///
/// Expected behavior:
/// - the request has no `Authorization` header.
#[test]
fn with_no_credential_none_is_presented() {
    let desk = Desk::serving(None);
    desk.reply(answered(200, &json!({"verdict": "stop"}), &[]));

    let _ = beat(
        &Server::told(Some(&desk.address), Some("shop"), &told(&[])).unwrap(),
        0,
    );

    assert_eq!(desk.asked()[0].headers.get("authorization"), None);
}

/// A server's problem is the call's refusal, member for member, with the wait that it gives.
///
/// Scenario: a beat is answered `unavailable` with `Retry-After: 15`, and then with the same problem with the header as a date, as a number that 64 bits do not hold, and with no such header.
///
/// Expected behavior:
/// - the refusal holds the problem's class, reason, title, details and fix;
/// - its wait is 15 seconds where the header gives seconds, and none where it gives a date, a number past what 64 bits hold, or is not there.
#[test]
fn a_problem_is_carried_whole() {
    let desk = Desk::serving(None);
    desk.reply(answered(
        503,
        &unavailable(),
        &[PROBLEM, ("Retry-After", "15")],
    ));
    desk.reply(answered(
        503,
        &unavailable(),
        &[PROBLEM, ("Retry-After", DATE)],
    ));
    desk.reply(answered(
        503,
        &unavailable(),
        &[PROBLEM, ("Retry-After", PAST_64_BITS)],
    ));
    desk.reply(answered(503, &unavailable(), &[PROBLEM]));
    let server = Server::told(Some(&desk.address), Some("shop"), &told(&[])).unwrap();

    let said: Vec<_> = (0..4)
        .map(|_| refused(beat(&server, 0)))
        .map(|refusal| {
            (
                refusal.class(),
                refusal.reason().to_owned(),
                refusal.message().to_owned(),
                refusal.details().clone(),
                refusal.fix().to_owned(),
                refusal.retry_after_seconds(),
            )
        })
        .collect();

    let whole = |wait| {
        (
            Class::Transient,
            "unavailable".to_owned(),
            "The unavailable title.".to_owned(),
            Map::new(),
            "The unavailable fix.".to_owned(),
            wait,
        )
    };
    assert_eq!(
        said,
        [whole(Some(15)), whole(None), whole(None), whole(None)]
    );
}

/// What is neither the call's reply nor a problem is refused as `reply_unread`.
///
/// Scenario: a beat is answered with a reply whose `verdict` is no text, which the schema of the beat's reply refuses, so the test server serves it unjudged; a page with a status that refuses, a line that is no reply of HTTP, a length that is no number, a status line of 200 000 bytes, which is longer than the reader takes, and more headers than the reader takes. hyper refuses a head once it has read 64 KiB of it without its end, so a head of a little more than 64 KiB that comes in one piece may be read; the Python package's reader refuses a line past 64 KiB exactly, and its case is of 70 000 bytes.
///
/// Expected behavior:
/// - the call is refused as `generic`'s `reply_unread`, with the status where one came before the reader refused the reply: hyper refuses a reply's head whole, so a length that is no number and the headers past the hundredth give none, where the Python package's reader gives the status that it read first.
#[test]
fn a_reply_that_is_neither_the_calls_nor_a_problem_is_unread() {
    let long = [
        b"HTTP/1.1 200 ".as_slice(),
        &vec![b'x'; 200_000],
        b"\r\n\r\n",
    ]
    .concat();
    let many = [
        b"HTTP/1.1 200 OK\r\n".as_slice(),
        &b"A: b\r\n".repeat(101),
        b"\r\n",
    ]
    .concat();
    let cases = [
        (
            answered(200, &json!({"verdict": 1}), &[]).unjudged(),
            json!({"status": 200}),
        ),
        (replied(400, b"<html></html>", &[]), json!({"status": 400})),
        (raw(b"HELLO\r\n\r\n"), json!({})),
        (
            raw(b"HTTP/1.1 200 OK\r\nContent-Length: x\r\n\r\n"),
            json!({}),
        ),
        (raw(&long), json!({})),
        (raw(&many), json!({})),
    ];

    for (case, (reply, details)) in cases.into_iter().enumerate() {
        let desk = Desk::serving(None);
        desk.reply(reply);

        let refusal = refused(beat(
            &Server::told(Some(&desk.address), Some("shop"), &told(&[])).unwrap(),
            0,
        ));

        assert_eq!(
            (refusal.class(), refusal.reason(), refusal.details().clone()),
            (Class::Generic, "reply_unread", members(details)),
            "case {case}"
        );
    }
}

/// Where the server's reply does not come, the call is refused as `server_unreachable`.
///
/// Scenario: a beat is answered by something in front of the server with a page and a wait, with each status that one answers so, and then by a connection that closes before a reply, within its headers, within its body as its length counts it, between its chunks, and within a chunk.
///
/// Expected behavior:
/// - the call is refused as `transient`'s `server_unreachable`, naming the server and why;
/// - the wait is the one that the header gives, where one does.
#[test]
fn a_reply_that_does_not_come_from_the_server_is_no_reply() {
    let mut cases: Vec<_> = [429, 502, 503, 504]
        .into_iter()
        .map(|status| {
            (
                replied(status, b"<html></html>", &[("Retry-After", "3")]),
                format!("status {status}, with no problem"),
                Some(3),
            )
        })
        .collect();
    for cut in [
        b"".as_slice(),
        b"HTTP/1.1 200 OK\r\n",
        b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\n{}",
        b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n9\r\n{\"verdict\r\n",
        b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n9\r\n{\"ve",
    ] {
        cases.push((raw(cut), "the connection failed: ".to_owned(), None));
    }

    for (reply, why, wait) in cases {
        let desk = Desk::serving(None);
        desk.reply(reply);

        let refusal = refused(beat(
            &Server::told(Some(&desk.address), Some("shop"), &told(&[])).unwrap(),
            0,
        ));

        assert_eq!(
            (refusal.class(), refusal.reason()),
            (Class::Transient, "server_unreachable")
        );
        assert_eq!(refusal.details()["server"], json!(desk.address));
        assert!(
            refusal.details()["why"].as_str().unwrap().starts_with(&why),
            "{refusal:?}"
        );
        assert_eq!(refusal.retry_after_seconds(), wait);
    }
}

/// A connection that is refused is no reply.
///
/// Scenario: a beat is asked of a port on which nothing listens.
///
/// Expected behavior:
/// - the call is refused as `server_unreachable`, saying that the connection failed.
#[test]
fn a_server_that_no_one_listens_for_is_no_reply() {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();

    let refusal = refused(beat(
        &Server::told(
            Some(&format!("http://127.0.0.1:{port}")),
            Some("shop"),
            &told(&[]),
        )
        .unwrap(),
        0,
    ));

    assert_eq!(refusal.reason(), "server_unreachable");
    assert!(
        refusal.details()["why"]
            .as_str()
            .unwrap()
            .starts_with("the connection failed: ")
    );
}

/// A reply is waited for the time that the call asks the server to hold it, and a bound of 60 seconds more.
///
/// Scenario: a beat is answered after half a second; then, with the clock stopped so that time passes only while the program waits, a beat that asks a hold of one second and one that asks none are asked of a server that answers neither.
///
/// Expected behavior:
/// - the first is answered;
/// - the two others are refused as `server_unreachable` after 61 seconds of the stopped clock and after 60, each saying so.
#[test]
fn a_reply_is_waited_for_beyond_the_hold_and_no_longer() {
    let desk = Desk::serving(None);
    desk.reply(go_on().late(Duration::from_millis(500)));
    let server = Server::told(Some(&desk.address), Some("shop"), &told(&[])).unwrap();
    let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let unanswered = Server::told(
        Some(&format!("http://{}", silent.local_addr().unwrap())),
        Some("shop"),
        &told(&[]),
    )
    .unwrap();

    let late = beat(&server, 0);
    let waited: Vec<_> = [1, 0]
        .into_iter()
        .map(|hold| {
            let stopped = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .start_paused(true)
                .build()
                .unwrap();
            stopped.block_on(async {
                let started = tokio::time::Instant::now();
                let refusal = unanswered
                    .call::<BeatReplyRead>(
                        kinegraph_sdk::Context::Runs,
                        "beat",
                        &json!({"protocol": 1, "key": "k1", "attempt": 1}),
                        hold,
                    )
                    .await
                    .unwrap_err();
                (started.elapsed(), refusal.details()["why"].clone())
            })
        })
        .collect();

    assert_eq!(
        late,
        Ok(Answered {
            reply: BeatReplyRead {
                verdict: Word::Known(BeatVerdict::GoOn)
            }
        })
    );
    assert_eq!(
        waited,
        [
            (
                Duration::from_secs(61),
                json!("no reply came within 61 seconds")
            ),
            (
                Duration::from_secs(60),
                json!("no reply came within 60 seconds")
            )
        ]
    );
}

/// A body sent in chunks, or until the connection closes, is read whole.
///
/// Scenario: a beat is answered with a body in three chunks with an extension and a trailer, and then with one that has no length and ends where the connection does.
///
/// Expected behavior:
/// - each is answered with the call's reply.
#[test]
fn a_body_is_read_whole_however_it_is_sent() {
    for reply in [
        raw(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n9;x=y\r\n{\"verdict\r\n9\r\n\": \"stop\"\r\n1\r\n}\r\n0\r\nA: b\r\n\r\n"),
        raw(b"HTTP/1.0 200 OK\r\n\r\n{\"verdict\": \"stop\"}"),
    ] {
        let desk = Desk::serving(None);
        desk.reply(reply);

        let answer = beat(&Server::told(Some(&desk.address), Some("shop"), &told(&[])).unwrap(), 0);

        assert_eq!(answer, Ok(Answered { reply: BeatReplyRead { verdict: Word::Known(BeatVerdict::Stop) } }));
    }
}
