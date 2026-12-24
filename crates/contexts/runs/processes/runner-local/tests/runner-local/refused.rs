// SPDX-License-Identifier: Apache-2.0
//! What the task does where the store refuses a write of a run or does not serve a call: a step refused as not the next or as made from another record is made again from what the store holds, one refused because the run ended drops the run, a hand-out that is refused is left out of the reply, and a call that the store does not serve is made again when the task next wakes, at most a minute later.

use std::time::Duration;

use kept_live_runs::{NotFired, NotHandedOut, NotRead, NotStepped};
use kinegraph_runner_local::TRIED_AGAIN;
use runs::Instant;

use crate::driver::handed;
use crate::kept::{Plant, Store};
use crate::{Server, case, on_one_thread};

/// A step that the store refuses as not the next to take, or as made from another record than the one that it holds, is made again from what the store holds, at the back of the queue.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is started, and the store refuses its first step, once with each of the two.
///
/// Expected behavior:
/// - the task reads the run's record again and makes the step again: the tables keep one step, which takes the `started`, and the record's attempt is then handed out.
#[test]
fn a_step_refused_as_behind_the_store_is_made_again_from_it() {
    for refused in [NotStepped::NotNext, NotStepped::OtherRecord] {
        let server = Server::new();
        server.store.plant("step", 1, Plant::Stepped(refused));
        let jobs = on_one_thread(async {
            let (runner, _task) = server.going();
            let _ = server.start(&runner, &case("thin_big")).await;
            handed(&runner).await
        });
        assert_eq!(server.store.calls("parts"), 2, "{refused:?}");
        assert_eq!(server.store.calls("step"), 2, "{refused:?}");
        let steps = (server.store.written().into_iter()).filter(|written| written.method == "step");
        assert_eq!(steps.count(), 1, "{refused:?}");
        assert_eq!(jobs.len(), 1, "{refused:?}");
    }
}

/// A step that the store refuses because the run ended drops the run: the task makes no other step of it.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is started, and the store refuses its first step because the run ended.
///
/// Expected behavior:
/// - the task asks the step once, and the tables keep none; it then waits for its queue alone, and a worker's `take` is handed nothing.
#[test]
fn a_step_refused_as_ended_drops_the_run() {
    let server = Server::new();
    server
        .store
        .plant("step", 1, Plant::Stepped(NotStepped::Ended));
    let (wake, jobs) = on_one_thread(async {
        let (runner, _task) = server.going();
        let _ = server.start(&runner, &case("thin_big")).await;
        (runner.idle().await.unwrap(), handed(&runner).await)
    });
    assert_eq!(wake, None);
    assert_eq!(server.store.calls("step"), 1);
    assert!(server.store.written().is_empty());
    assert!(jobs.is_empty());
}

/// A hand-out that the store refuses is left out of the reply, and the attempt is handed out by a later `take`.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is stepped to its open attempt; the store refuses its hand-out, once with each of `ended`, `not_waiting`, `other_record` and `unavailable`; and a worker takes twice, with no wait.
///
/// Expected behavior:
/// - the first `take` is handed nothing, and the second is handed the attempt.
#[test]
fn a_hand_out_that_the_store_refuses_is_left_out_of_the_reply() {
    let refusals = [
        NotHandedOut::Ended,
        NotHandedOut::NotWaiting,
        NotHandedOut::OtherRecord,
        NotHandedOut::Unavailable,
    ];
    for refused in refusals {
        let server = Server::new();
        server.store.plant("hand_out", 1, Plant::HandedOut(refused));
        let (first, second) = on_one_thread(async {
            let (runner, _task) = server.going();
            let _ = server.start(&runner, &case("thin_big")).await;
            (handed(&runner).await, handed(&runner).await)
        });
        assert!(first.is_empty(), "{refused:?}");
        assert_eq!(second.len(), 1, "{refused:?}");
    }
}

/// A read or a write that the store does not serve is made again when the task next wakes, at most a minute later.
///
/// Scenario: a run of the two waits is started, which sets its timers 30 and 60 seconds on, and the clock is moved to the first; the store does not serve, once each: the run's first step; the read of the timers that came; and the first timer's firing.
///
/// Expected behavior:
/// - of the step, the task next wakes a minute after its refusal, and then makes it and fires the two timers that it sets, whose instants have come by then;
/// - of the read of the timers, it next wakes a minute after the refusal, and then fires both;
/// - of the firing, it next wakes at the second timer's instant, which is earlier, and then fires both.
#[test]
fn a_call_that_the_store_does_not_serve_is_made_again_at_most_a_minute_later() {
    let at = |seconds| crate::instant(crate::AT).later_by(Duration::from_secs(seconds));
    let again = TRIED_AGAIN.as_secs();
    let rows: [(&str, u32, Plant, Instant); 3] = [
        (
            "step",
            1,
            Plant::Stepped(NotStepped::Unavailable),
            at(again),
        ),
        (
            "timers",
            2,
            Plant::Unread(NotRead::Unavailable),
            at(30 + again),
        ),
        (
            "record_fired",
            1,
            Plant::Fired(NotFired::Unavailable),
            at(60),
        ),
    ];
    for (method, number, plant, expected) in rows {
        let server = Server::over(Store::default());
        server.store.plant(method, number, plant);
        let (wake, fired) = on_one_thread(async {
            let (runner, _task) = server.going();
            let _ = server.start(&runner, &case("two_waits")).await;
            let mut wake = runner.idle().await.unwrap();
            if method != "step" {
                server.move_to(at(30));
                wake = runner.idle().await.unwrap();
            }
            server.move_to(wake.unwrap());
            let _ = runner.idle().await.unwrap();
            let written = server.store.written();
            let fired = written
                .iter()
                .filter(|written| written.method == "record_fired");
            (wake, fired.count())
        });
        assert_eq!(wake, Some(expected), "{method}");
        let steps = (server.store.written().into_iter()).filter(|written| written.method == "step");
        assert!(steps.count() >= 1, "{method}");
        assert_eq!(fired, 2, "{method}");
    }
}
