// SPDX-License-Identifier: Apache-2.0
//! What `read` replies (API §4, §6, §7.1): the bytes that the use case writes of a record, `not_found` and each fault of what keeps the runs; and the places of held requests, which a `read` that waits takes and gives back, and without which it is refused with when to ask again.

use std::num::NonZeroU64;
use std::pin::pin;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use at_once::at_once;
use kinegraph_runner::Clock as _;
use kinegraph_runs::{Read, RunId};
use serde_json::{Value, json};
use starting::read;

use crate::{Server, keeping_deployments, keeping_runs, replied, sent, shop};

/// A read is replied to with the bytes that the use case writes of the record, as JSON with status 200.
///
/// Scenario: in `shop`, `orders` is started; a client sends `read` of its run, whole and after 1; and the use case is asked the same two of the same server.
///
/// Expected behavior:
/// - each reply has status 200 and is `application/json`;
/// - its body is byte for byte what the use case wrote: the record numbered 1 with the run's own fields, and the update numbered 1 with no `run`.
#[test]
fn a_read_is_replied_to_with_the_bytes_that_the_use_case_writes() {
    let server = Server::shop(1);
    let run = server.started();
    for (body, after) in [
        (json!({"run": run}), None),
        (json!({"run": run, "after": 1}), NonZeroU64::new(1)),
    ] {
        let reply = sent(&server, "/v1/spaces/shop/runs/read", &body.to_string());
        let asked = Read {
            run: RunId(run.clone()),
            after,
            wait_seconds: None,
        };
        let written = at_once(read(
            &server.runs,
            &server.waiters,
            &server.clock,
            &shop(),
            &asked,
        ))
        .unwrap()
        .unwrap();

        assert_eq!(reply.status, 200, "{body}");
        assert_eq!(reply.headers["content-type"], "application/json");
        assert_eq!(String::from_utf8(reply.body.clone()).unwrap(), written);
        assert_eq!(reply.json()["number"], 1);
    }
    assert_eq!(
        server.read(&json!({"run": run})).json()["run"]["run"],
        json!(run)
    );
    assert_eq!(
        server
            .read(&json!({"run": run, "after": 1}))
            .json()
            .get("run"),
        None
    );
}

/// A run that is not in the space is `not_found`; where what keeps the runs did not serve the read it is `unavailable`, with no `Retry-After`, and where what it holds cannot be read back, `internal_error`.
///
/// Scenario: `read` of a run that was never started is asked of a server with no fault, of one whose runs' adapter is unavailable at every call, and of one where it is unreadable.
///
/// Expected behavior:
/// - `not_found` with status 404, `unavailable` with 503 and no `Retry-After`, and `internal_error` with 500.
#[test]
fn a_run_not_in_the_space_is_not_found_and_a_fault_unavailable_or_internal_error() {
    let server = |fault: Option<keeping_runs::Fault>| {
        Server::over(
            fault.map_or_else(keeping_runs::Keeping::default, keeping_runs::Keeping::with),
            keeping_deployments::Keeping::default(),
            1,
        )
    };
    let servers = [
        (server(None), 404, "not_found"),
        (
            server(Some(keeping_runs::Fault::Unavailable)),
            503,
            "unavailable",
        ),
        (
            server(Some(keeping_runs::Fault::Unreadable)),
            500,
            "internal_error",
        ),
    ];
    for (server, status, reason) in servers {
        let reply = server.read(&json!({"run": "never-started"}));
        assert_eq!(reply.status, status, "{reason}");
        assert_eq!(reply.problem(), (reason.to_owned(), json!({})));
        assert_eq!(reply.headers.get("retry-after"), None, "{reason}");
    }
}

/// Returns the body of a `read` of `run` after 1 that waits for as long as 30 seconds.
fn waits(run: &str) -> Value {
    json!({"run": run, "after": 1, "wait_seconds": 30})
}

/// A `read` that waits holds a place from when it is asked until it is answered or dropped, and one that finds no place free is refused at once as `unavailable`, with `Retry-After: 15`, before anything of it is done.
///
/// Scenario: a server that holds one request open; in `shop`, `orders` is started; a `read` of its run that waits is polled; then a `read` that waits, of a run that was never started, is asked; the clock reaches the first one's end, and it is polled again; the second is asked again; then a third that waits is polled and dropped, and the second asked once more.
///
/// Expected behavior:
/// - the first is held, and the second is `unavailable`, with status 503 and `Retry-After: 15`: had it been read, it would be `not_found`;
/// - once its time is up, the first is replied to with status 200, and the second, asked again, is `not_found`;
/// - once the third is dropped, the second is `not_found` again.
#[test]
fn a_read_that_waits_holds_a_place_until_it_is_answered_or_dropped() {
    let server = Server::shop(1);
    let run = server.started();
    let began = server.clock.now();
    let (space, held, never) = (shop(), waits(&run), waits("never-started"));
    let mut context = Context::from_waker(Waker::noop());
    let mut first = pin!(server.answer_read(&space, held.as_object().unwrap()));

    assert!(first.as_mut().poll(&mut context).is_pending());
    let refused = server.read(&never);
    assert_eq!(refused.status, 503);
    assert_eq!(refused.problem(), ("unavailable".to_owned(), json!({})));
    assert_eq!(refused.headers["retry-after"], "15");

    server
        .clock
        .move_to(began.later_by(Duration::from_secs(30)));
    let Poll::Ready(answered) = first.as_mut().poll(&mut context) else {
        panic!("the first read is answered once its time is up");
    };
    assert_eq!(replied(answered).status, 200);
    assert_eq!(server.read(&never).problem().0, "not_found");

    {
        let mut third = pin!(server.answer_read(&space, held.as_object().unwrap()));
        assert!(third.as_mut().poll(&mut context).is_pending());
        assert_eq!(server.read(&never).status, 503);
    }
    assert_eq!(server.read(&never).problem().0, "not_found");
}

/// A `read` that waits for nothing takes no place: one with no `wait_seconds`, or with 0, is answered while every place is held.
///
/// Scenario: a server that holds one request open; in `shop`, `orders` is started; a `read` of its run that waits is polled; then its run is read after 1 with no `wait_seconds`, and with 0.
///
/// Expected behavior:
/// - each of the two is replied to with status 200, numbered 1.
#[test]
fn a_read_that_waits_for_nothing_takes_no_place() {
    let server = Server::shop(1);
    let run = server.started();
    let (space, held) = (shop(), waits(&run));
    let mut context = Context::from_waker(Waker::noop());
    let mut first = pin!(server.answer_read(&space, held.as_object().unwrap()));

    assert!(first.as_mut().poll(&mut context).is_pending());
    for body in [
        json!({"run": run, "after": 1}),
        json!({"run": run, "after": 1, "wait_seconds": 0}),
    ] {
        let reply = server.read(&body);
        assert_eq!(reply.status, 200, "{body}");
        assert_eq!(reply.json()["number"], 1, "{body}");
    }
}
