// SPDX-License-Identifier: Apache-2.0
//! What `take` replies (API §4, §6, §7.1; worker §3): the jobs that the runner hands the worker, or none; and a `take` that waits, held open until the runner answers it, counted among the requests held open, judged as every request is, and refused with when to ask again where as many are held open as there may be, the runner not asked.

use std::pin::pin;
use std::task::{Context, Poll, Waker};

use access::Role;
use serde_json::json;

use crate::{Replied, Server, on_one_thread, replied, sent, shop, taken};

/// Holds that `reply` is `unavailable` with `Retry-After: 15`, given at once.
fn refused_for_their_number(reply: &Replied) {
    assert_eq!(reply.status, 503);
    assert_eq!(reply.problem(), ("unavailable".to_owned(), json!({})));
    assert_eq!(reply.headers["retry-after"], "15");
}

/// A `take` is replied to with the jobs that the runner hands the worker, as JSON.
///
/// Scenario: in `shop`, a run of the thin workflow is started with an order of 500 cents, which opens its refund's first attempt; a worker takes `shop.refund@1` with no wait.
///
/// Expected behavior:
/// - it is replied to with status 200, as `application/json`, and one job: the first attempt of a job of `shop`.
#[test]
fn a_take_is_replied_to_with_the_jobs_that_the_runner_hands_out() {
    on_one_thread(async {
        let server = Server::new().await;
        let _ = server.started().await;

        let reply = server.take(&taken(None)).await;
        assert_eq!(reply.status, 200);
        assert_eq!(reply.headers["content-type"], "application/json");
        let jobs = reply.json()["jobs"].as_array().unwrap().clone();
        assert_eq!(jobs.len(), 1, "{jobs:?}");
        assert_eq!(
            (jobs[0]["attempt"].clone(), jobs[0]["space"].clone()),
            (json!(1), json!("shop"))
        );
    });
}

/// A `take` of which no attempt may be handed out is replied to with no job.
///
/// Scenario: in `shop`, where no run was started, a worker takes `shop.refund@1` with no wait.
///
/// Expected behavior:
/// - it is replied to with status 200, and an empty list of jobs.
#[test]
fn a_take_with_no_attempt_is_replied_to_with_none() {
    on_one_thread(async {
        let server = Server::new().await;

        let reply = server.take(&taken(None)).await;
        assert_eq!((reply.status, reply.json()), (200, json!({"jobs": []})));
    });
}

/// A `take` that waits is held open until a step opens an attempt that it may be handed, and is then replied to with it (worker §3).
///
/// Scenario: in `shop`, where no run was started, a worker's `take` that waits 60 seconds is polled once, and again once the runner has nothing left to do; a run of the thin workflow is then started with an order of 500 cents, and the `take` is polled again.
///
/// Expected behavior:
/// - at both of its first two polls it is held, with no reply, so the runner holds it and does not answer it at once;
/// - once the run's first step has opened its refund's first attempt, it is replied to with status 200 and that one job.
#[test]
fn a_take_held_open_is_answered_once_a_step_opens_an_attempt() {
    on_one_thread(async {
        let server = Server::new().await;
        let (space, body) = (shop(), taken(Some(60)));
        let mut context = Context::from_waker(Waker::noop());
        let mut held = pin!(server.answer_take(&space, body.as_object().unwrap()));
        assert!(held.as_mut().poll(&mut context).is_pending());
        let _ = server.runner.idle().await.unwrap();
        assert!(held.as_mut().poll(&mut context).is_pending());

        let _ = server.started().await;
        let Poll::Ready(reply) = held.as_mut().poll(&mut context) else {
            panic!("the held take is answered once an attempt is open");
        };
        let reply = replied(reply);
        assert_eq!(reply.status, 200);
        assert_eq!(reply.json()["jobs"].as_array().unwrap().len(), 1);
    });
}

/// A `take` that would be held open past as many requests as there may be is refused at once as `unavailable`, with `Retry-After: 15`, and the runner is not asked, so it hands nothing to it (API §6).
///
/// Scenario: a server that holds two requests open; in `shop`, where no run was started, two `take`s that wait 60 seconds are polled once each, and a third is polled once; a run of the thin workflow is then started with an order of 500 cents, which opens one attempt, and the first two are polled again; then a `take` that waits for nothing is asked.
///
/// Expected behavior:
/// - the first two are held, and the third is `unavailable`, with status 503 and `Retry-After: 15`, at its first poll;
/// - of the first two, one is replied to with the one job, and the other is still held;
/// - the `take` that waits for nothing is handed no job.
#[test]
fn a_take_past_the_requests_held_open_is_unavailable_with_retry_after_and_hands_out_nothing() {
    on_one_thread(async {
        let server = Server::holding(2).await;
        let (space, body) = (shop(), taken(Some(60)));
        let mut context = Context::from_waker(Waker::noop());
        let mut first = pin!(server.answer_take(&space, body.as_object().unwrap()));
        let mut second = pin!(server.answer_take(&space, body.as_object().unwrap()));
        assert!(first.as_mut().poll(&mut context).is_pending());
        assert!(second.as_mut().poll(&mut context).is_pending());
        let mut third = pin!(server.answer_take(&space, body.as_object().unwrap()));
        let Poll::Ready(third) = third.as_mut().poll(&mut context) else {
            panic!("a take past the requests held open is answered at once");
        };
        refused_for_their_number(&replied(third));

        let _ = server.started().await;
        let answered: Vec<usize> = [first.as_mut(), second.as_mut()]
            .into_iter()
            .filter_map(|held| match held.poll(&mut context) {
                Poll::Ready(reply) => Some(replied(reply).json()["jobs"].as_array()?.len()),
                Poll::Pending => None,
            })
            .collect();
        assert_eq!(answered, [1]);
        assert_eq!(server.handed().await, Vec::<serde_json::Value>::new());
    });
}

/// A `take` is counted among the requests held open where it waits for a second or more: one with no `wait_seconds`, or with 0, is answered while as many are held open as there may be, and one of 1 is refused for their number.
///
/// Scenario: a server that holds one request open; in `shop`, where no run was started, a `take` that waits 60 seconds is polled once; then a `take` with no `wait_seconds`, one with 0, and one with 1 are asked.
///
/// Expected behavior:
/// - the first two are each replied to with status 200 and no job;
/// - the third is `unavailable`, with status 503 and `Retry-After: 15`.
#[test]
fn a_take_that_waits_for_nothing_is_answered_past_the_requests_held_open() {
    on_one_thread(async {
        let server = Server::holding(1).await;
        let (space, body) = (shop(), taken(Some(60)));
        let mut context = Context::from_waker(Waker::noop());
        let mut held = pin!(server.answer_take(&space, body.as_object().unwrap()));
        assert!(held.as_mut().poll(&mut context).is_pending());

        for body in [taken(None), taken(Some(0))] {
            let reply = server.take(&body).await;
            assert_eq!(
                (reply.status, reply.json()),
                (200, json!({"jobs": []})),
                "{body}"
            );
        }
        refused_for_their_number(&server.take(&taken(Some(1))).await);
    });
}

/// A `take` that waits is judged as every request is before the number of the requests held open refuses it (API §3, §6): its permission, its protocol and its body.
///
/// Scenario: of a server that may hold no request open, `take`s that wait 60 seconds are asked: one sent by a viewer; one whose `protocol` is 2; one whose `max_jobs` is 101; and one of a whole body.
///
/// Expected behavior:
/// - the first is `forbidden`, the second `version_unspoken` and the third `malformed`, each with no `Retry-After`;
/// - the last is `unavailable`, with status 503 and `Retry-After: 15`.
#[test]
fn a_take_is_judged_before_the_requests_held_open_refuse_it() {
    on_one_thread(async {
        let server = Server::holding(0).await;
        let body = taken(Some(60));
        let viewer = sent(&server, "take", Role::Viewer, &body.to_string()).await;
        let mut unspoken = body.clone();
        unspoken["protocol"] = json!(2);
        let mut past = body.clone();
        past["max_jobs"] = json!(101);

        for (reply, reason) in [
            (viewer, "forbidden"),
            (server.take(&unspoken).await, "version_unspoken"),
            (server.take(&past).await, "malformed"),
        ] {
            assert_eq!(reply.problem().0, reason);
            assert_eq!(reply.headers.get("retry-after"), None, "{reason}");
        }
        refused_for_their_number(&server.take(&body).await);
    });
}

/// A `take` that waits holds nothing open once it is answered, nor once it is dropped unanswered.
///
/// Scenario: a server that holds one request open; in `shop`, a run of the thin workflow is started with an order of 500 cents, which opens one attempt; a `take` that waits 60 seconds is asked, and the count is looked at; then another is polled once and dropped, and the count is looked at again.
///
/// Expected behavior:
/// - the first is replied to with the one job, and then one request may be held open;
/// - the second is held while it is polled, and once it is dropped one request may be held open.
#[test]
fn a_take_that_is_answered_or_dropped_holds_nothing_open() {
    on_one_thread(async {
        let server = Server::holding(1).await;
        let _ = server.started().await;
        let (space, body) = (shop(), taken(Some(60)));

        let reply = server.take(&body).await;
        assert_eq!(reply.json()["jobs"].as_array().unwrap().len(), 1);
        assert!(server.holds.hold().is_some(), "held once it is answered");

        {
            let mut context = Context::from_waker(Waker::noop());
            let mut held = pin!(server.answer_take(&space, body.as_object().unwrap()));
            assert!(held.as_mut().poll(&mut context).is_pending());
            assert!(server.holds.hold().is_none());
        }
        assert!(server.holds.hold().is_some(), "held once it is dropped");
    });
}
