// SPDX-License-Identifier: Apache-2.0
//! What the task does where the store keeps a write and its answer is lost, so that the write is answered `Unavailable` (local §2, §3, §4): the task reads the run, the timers and the limits again at most a minute later, and goes on from what was kept, with no server started again. Each test plants `AnswerLost` at one write: a settlement, a limit's failure, a timer's firing, a step that sets a timer, and a hand-out.

use kinegraph_runner::{Unavailable, observed};
use kinegraph_runner_local::NotAnswered;
use runs::{RunId, SettleReply};

use crate::driver::{asked, handed, is_live, ran, settled, take};
use crate::limits::{after, made, timed};
use crate::plants::{Method, Plant};
use crate::{Server, case, on_one_thread, shop};

/// Returns how many writes of `run` by `method` the tables of `server` keep.
fn kept(server: &Server, run: &RunId, method: Method) -> usize {
    (server.store.written().iter())
        .filter(|written| written.method == method && written.run == *run)
        .count()
}

/// Returns the number of each attempt that the steps of `run` kept on `server` asked for, in the order asked.
fn attempts(server: &Server, run: &RunId) -> Vec<u32> {
    (asked(server, run).iter())
        .map(|attempt| attempt.attempt.get())
        .collect()
}

/// A settlement that was kept and not answered is taken with no restart, once.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents waits on its one attempt, which is handed out; its worker settles it with its success, which the tables keep and which is answered `Unavailable`; the worker settles it again; then the clock is moved a minute on.
///
/// Expected behavior:
/// - the first `settle` is answered unavailable, and the second `ended`;
/// - a minute on, the run has ended as the case says, by two steps, the start's and the settlement's;
/// - the tables keep one settlement of the run.
#[test]
fn a_settlement_kept_and_not_answered_is_taken_with_no_restart() {
    let server = Server::new();
    let at = server.now();
    let plant = Plant::AnswerLost;
    server.store.plant(Method::RecordSettled, 1, plant);
    let big = case("thin_big");
    let run = on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &big).await;
        let job = handed(&runner).await.remove(0);
        let body = settled(&big, &job).unwrap();
        let first = runner.settle(&shop(), &body).await;
        assert_eq!(first, Err(NotAnswered::Unavailable));
        let second = runner.settle(&shop(), &body).await;
        assert_eq!(second, Ok(SettleReply::Ended));
        let _ = runner.idle().await.unwrap();
        server.move_to(after(at, 60));
        let _ = runner.idle().await.unwrap();
        run
    });
    assert!(!is_live(&server.record(&run)), "the run stands");
    assert_eq!(observed(&ran(&server, &run)), big.expected);
    assert_eq!(kept(&server, &run, Method::Step), 2);
    assert_eq!(kept(&server, &run, Method::RecordSettled), 1);
}

/// A failure that the engine makes of an attempt at its limit, and that was kept and not answered, is taken with no restart, and a worker's calls are served again.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents, its refund taking 300 seconds, is started and its attempt handed out at once; 90 seconds on, as its 90 seconds with no beat come, the tables keep the record of the failure that the engine makes of it, which is answered `Unavailable`; a worker takes then, and again a minute on.
///
/// Expected behavior:
/// - the first `take` is answered unavailable;
/// - a minute on, the run has gone on from one `attempt.lost`, recorded 90 seconds on, and asks for its second attempt;
/// - the second `take` is handed that attempt.
#[test]
fn a_limit_s_failure_kept_and_not_answered_is_taken_with_no_restart() {
    let server = timed(300);
    let at = server.now();
    let plant = Plant::AnswerLost;
    server.store.plant(Method::RecordSettled, 1, plant);
    on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &case("thin_big")).await;
        assert_eq!(handed(&runner).await.len(), 1);
        server.move_to(after(at, 90));
        let first = runner.take(&shop(), &take(None)).await;
        assert_eq!(first, Err(Unavailable));
        server.move_to(after(at, 150));
        let _ = runner.idle().await.unwrap();
        let lost = vec![("attempt.lost".to_owned(), after(at, 90))];
        assert_eq!(made(&server, &run), lost);
        assert_eq!(attempts(&server, &run), [1, 2], "the run stands");
        let second = runner.take(&shop(), &take(None)).await.unwrap();
        let numbers: Vec<u32> = (second.jobs.iter()).map(|job| job.attempt.get()).collect();
        assert_eq!(numbers, [2]);
    });
}

/// A timer's firing that was kept and not answered is taken with no restart, and the timer fires once.
///
/// Scenario: a run of the thin workflow with an order of 100 cents or less waits on its one timer; the clock is moved to its instant, where the tables keep its firing, which is answered `Unavailable`; then the clock is moved a minute on.
///
/// Expected behavior:
/// - at the timer's instant, the run is live;
/// - a minute on, it has ended as the case says, and the tables keep one firing.
#[test]
fn a_timer_s_firing_kept_and_not_answered_is_taken_with_no_restart() {
    let server = Server::new();
    server
        .store
        .plant(Method::RecordFired, 1, Plant::AnswerLost);
    let small = case("thin_small");
    let run = on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &small).await;
        let timer = runner.idle().await.unwrap().unwrap();
        server.move_to(timer);
        let _ = runner.idle().await.unwrap();
        assert!(is_live(&server.record(&run)));
        server.move_to(after(timer, 60));
        let _ = runner.idle().await.unwrap();
        run
    });
    assert!(!is_live(&server.record(&run)), "the run stands");
    assert_eq!(observed(&ran(&server, &run)), small.expected);
    assert_eq!(kept(&server, &run, Method::RecordFired), 1);
}

/// A timer that was set by a step that was kept and not answered fires at its instant, or, where its instant comes before the timers are read again, at that read, a minute at most after the step.
///
/// Scenario: apart, each the one run of its server: a run of the thin workflow with an order of 100 cents or less, whose first step sets a timer of 30 days, and one of the two waits, whose first step sets a timer of 30 seconds and one of 60; the tables keep that step, which is answered `Unavailable`; the clock is moved to a second before the instant at which the first timer is to fire, 30 days on for the first run and a minute on for the second, then to that instant, and then to each instant at which the task says that it next wakes.
///
/// Expected behavior:
/// - of each, a second before that instant no timer has fired and the task next wakes at it; and at it each timer whose instant has come has: the one of the first run, and the two of the second;
/// - each run ends as its case says, its first step kept once.
#[test]
fn a_timer_set_by_a_step_kept_and_not_answered_fires() {
    let rows = [("thin_small", 30 * 24 * 60 * 60, 1), ("two_waits", 60, 2)];
    for (name, seconds, fired) in rows {
        let server = Server::new();
        let started = server.now();
        let fires = after(started, seconds);
        server.store.plant(Method::Step, 1, Plant::AnswerLost);
        let case = case(name);
        let run = on_one_thread(async {
            let (runner, _task) = server.going();
            let run = server.start(&runner, &case).await;
            let _ = runner.idle().await.unwrap();
            server.move_to(after(started, seconds - 1));
            let wake = runner.idle().await.unwrap();
            assert_eq!(wake, Some(fires), "{name}: no timer wakes the task");
            assert_eq!(kept(&server, &run, Method::RecordFired), 0, "{name}");
            server.move_to(fires);
            let mut wake = runner.idle().await.unwrap();
            assert_eq!(kept(&server, &run, Method::RecordFired), fired, "{name}");
            while let Some(at) = wake {
                server.move_to(at);
                wake = runner.idle().await.unwrap();
            }
            run
        });
        let first = (server.store.written().into_iter())
            .filter(|written| written.taken.is_some_and(|taken| taken.get() == 1));
        assert_eq!(first.count(), 1, "{name}");
        assert_eq!(observed(&ran(&server, &run)), case.expected, "{name}");
    }
}

/// An attempt whose hand-out was kept and not answered is lost on time, at its limit after the hand-out, though no worker holds it.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents, its refund taking 300 seconds, is stepped to its open attempt; a worker takes, and the tables keep the hand-out, which is answered `Unavailable`; the clock is moved a minute on, and then to the instant at which the task says that it next wakes.
///
/// Expected behavior:
/// - the `take` is answered unavailable;
/// - a minute on, nothing is recorded of the attempt, and the task next wakes 90 seconds after the hand-out;
/// - `attempt.lost` is recorded then, and the run asks for its second attempt.
#[test]
fn an_attempt_whose_hand_out_was_kept_and_not_answered_is_lost_on_time() {
    let server = timed(300);
    let at = server.now();
    server.store.plant(Method::HandOut, 1, Plant::AnswerLost);
    on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &case("thin_big")).await;
        let _ = runner.idle().await.unwrap();
        let reply = runner.take(&shop(), &take(None)).await;
        assert_eq!(reply, Err(Unavailable));
        assert_eq!(kept(&server, &run, Method::HandOut), 1);
        server.move_to(after(at, 60));
        let wake = runner.idle().await.unwrap();
        assert_eq!(made(&server, &run), Vec::new());
        assert_eq!(wake, Some(after(at, 90)), "the limit wakes the task late");
        server.move_to(after(at, 90));
        let _ = runner.idle().await.unwrap();
        let lost = vec![("attempt.lost".to_owned(), after(at, 90))];
        assert_eq!(made(&server, &run), lost);
        assert_eq!(attempts(&server, &run), [1, 2]);
    });
}
