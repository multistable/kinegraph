// SPDX-License-Identifier: Apache-2.0
//! What `read` replies (API §4, §6, §7.1): the bytes that the use case writes of a record, `not_found` and each fault of what keeps the runs; and a `read` that waits, counted among the requests held open, judged as every request is, and refused with when to ask again where as many are held open as there may be.

use std::future::{Future, pending};
use std::num::NonZeroU64;
use std::pin::pin;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use at_once::at_once;
use kinegraph_access::Space;
use kinegraph_graphs::WorkflowName;
use kinegraph_kept_runs::{Keep, KeptParts, KeptRuns, KeptStart, NotKept, NotRead};
use kinegraph_runner::Clock as _;
use kinegraph_runs::record::RecordWrite;
use kinegraph_runs::{Read, RunId, StartKey};
use serde_json::{Value, json};
use starting::read;

use kinegraph_run_calls::answer_read;

use crate::held::refused_for_their_number;
use crate::{Replied, Server, keeping_deployments, keeping_runs, replied, sent, shop};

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

/// Returns `reply`, which a request refused for the number of the requests held open is given at once.
fn answered_at_once(reply: Poll<Replied>) -> Replied {
    let Poll::Ready(reply) = reply else {
        panic!("a read refused for the requests held open is answered at once");
    };
    reply
}

/// A `read` that waits is counted among the requests held open from when it is asked until it is answered or dropped, and one that would be held open past as many as there may be is refused at once as `unavailable`, with `Retry-After: 15`, nothing of it waited for.
///
/// Scenario: a server that holds one request open; in `shop`, `orders` is started; a `read` of its run that waits is polled; a second is polled; the clock reaches the first one's end, and the first is polled again; a second is polled again; then a third is polled and held, a second polled, the third dropped, and a second polled once more.
///
/// Expected behavior:
/// - the first is held open, and the second is `unavailable`, with status 503 and `Retry-After: 15`, at once;
/// - once its time is up, the first is replied to with status 200, and the second is then held open;
/// - while the third is held open the second is refused so, and once it is dropped the second is held open.
#[test]
fn a_read_that_waits_is_held_open_until_it_is_answered_or_dropped() {
    let server = Server::shop(1);
    let run = server.started();
    let began = server.clock.now();
    let (space, held) = (shop(), waits(&run));
    let mut context = Context::from_waker(Waker::noop());
    let mut first = pin!(server.answer_read(&space, held.as_object().unwrap()));

    assert!(first.as_mut().poll(&mut context).is_pending());
    refused_for_their_number(&answered_at_once(server.read_once(&held)));

    server
        .clock
        .move_to(began.later_by(Duration::from_secs(30)));
    let Poll::Ready(answered) = first.as_mut().poll(&mut context) else {
        panic!("the first read is answered once its time is up");
    };
    assert_eq!(replied(answered).status, 200);
    assert!(server.read_once(&held).is_pending());

    {
        let mut third = pin!(server.answer_read(&space, held.as_object().unwrap()));
        assert!(third.as_mut().poll(&mut context).is_pending());
        refused_for_their_number(&answered_at_once(server.read_once(&held)));
    }
    assert!(server.read_once(&held).is_pending());
}

/// A `read` is counted among the requests held open where it waits for a second or more: one with no `wait_seconds`, or with 0, is answered while as many are held open as there may be, and one of 1 is refused for their number.
///
/// Scenario: a server that holds one request open; in `shop`, `orders` is started; a `read` of its run that waits is polled; then its run is read after 1 with no `wait_seconds`, with 0, and with 1.
///
/// Expected behavior:
/// - the first two are each replied to with status 200, numbered 1;
/// - the third is `unavailable`, with status 503 and `Retry-After: 15`, at once.
#[test]
fn a_read_is_held_open_where_it_waits_for_a_second_or_more() {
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
    refused_for_their_number(&answered_at_once(
        server.read_once(&json!({"run": run, "after": 1, "wait_seconds": 1})),
    ));
}

/// A `read` that waits is judged as every request is before the number of the requests held open refuses it (API §3, §6): of a run that is not in the space it is `not_found` however many are held open, and where what keeps the runs meets a fault, the fault's reply.
///
/// Scenario: of servers that may hold no request open, a `read` that waits is asked: of a run that was never started, of a server with no fault, of one whose runs' adapter is unavailable at every call, and of one where it is unreadable; and, of the server with no fault, of a run of `orders` started in `shop`. Then the same read of a run never started is asked of a server that may hold one open.
///
/// Expected behavior:
/// - of the run never started, `not_found` with status 404, `unavailable` with 503 and no `Retry-After`, and `internal_error` with 500, each at once;
/// - of the started run, `unavailable` with 503 and `Retry-After: 15`, at once;
/// - of the server that may hold one open, `not_found`.
#[test]
fn a_read_that_waits_is_judged_before_the_requests_held_open_refuse_it() {
    let server = |fault: Option<keeping_runs::Fault>, held| {
        Server::over(
            fault.map_or_else(keeping_runs::Keeping::default, keeping_runs::Keeping::with),
            keeping_deployments::Keeping::default(),
            held,
        )
    };
    let never = waits("never-started");
    for (server, status, reason) in [
        (server(None, 0), 404, "not_found"),
        (
            server(Some(keeping_runs::Fault::Unavailable), 0),
            503,
            "unavailable",
        ),
        (
            server(Some(keeping_runs::Fault::Unreadable), 0),
            500,
            "internal_error",
        ),
        (server(None, 1), 404, "not_found"),
    ] {
        let Poll::Ready(reply) = server.read_once(&never) else {
            panic!("{reason} is answered at once");
        };
        assert_eq!(reply.status, status, "{reason}");
        assert_eq!(reply.problem(), (reason.to_owned(), json!({})));
        assert_eq!(reply.headers.get("retry-after"), None, "{reason}");
    }

    let full = Server::shop(0);
    let run = full.started();
    refused_for_their_number(&answered_at_once(full.read_once(&waits(&run))));
}

/// What keeps the runs and answers no call: each stays pending, as a store does that has not answered yet.
struct Unanswered;

impl KeptRuns for Unanswered {
    fn named(
        &self,
        _: &Space,
        _: &WorkflowName,
        _: &StartKey,
    ) -> impl Future<Output = Result<Option<RunId>, NotRead>> + Send {
        pending()
    }

    fn start(
        &self,
        _: &Space,
        _: &KeptStart,
    ) -> impl Future<Output = Result<Keep, NotKept>> + Send {
        pending()
    }

    fn parts(
        &self,
        _: &Space,
        _: &RunId,
        _: Option<NonZeroU64>,
    ) -> impl Future<Output = Result<Option<KeptParts>, NotRead>> + Send {
        pending()
    }

    fn write(
        &self,
        _: &Space,
        _: &RunId,
        _: &RecordWrite,
    ) -> impl Future<Output = Result<(), NotKept>> + Send {
        pending()
    }
}

/// A `read` that waits for nothing holds nothing open while it is answered (API §6: one that a server answers at once holds nothing open): while its read of the store is not done, the one request that may be held open is free.
///
/// Scenario: a server that holds one request open; in `shop`, `orders` is started; a `read` of its run after 1 with no `wait_seconds` is asked of a store that has not answered, and polled once, and kept unanswered; then a `read` of the run that waits is polled once, of the server's own store.
///
/// Expected behavior:
/// - the first is pending at the store;
/// - the second is held open, pending, and not refused for the number of requests held open.
#[test]
fn a_read_that_waits_for_nothing_holds_nothing_open_while_it_is_answered() {
    let server = Server::shop(1);
    let run = server.started();
    let (space, unwaited) = (shop(), json!({"run": run, "after": 1}));
    let mut context = Context::from_waker(Waker::noop());
    let mut first = pin!(answer_read(
        &space,
        unwaited.as_object().unwrap(),
        &Unanswered,
        &server.waiters,
        &server.clock,
        &server.holds,
    ));

    assert!(first.as_mut().poll(&mut context).is_pending());
    assert!(
        server.read_once(&waits(&run)).is_pending(),
        "a read that waits is refused while one that waits for nothing is answered"
    );
}
