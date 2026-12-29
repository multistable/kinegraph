// SPDX-License-Identifier: Apache-2.0
//! What the task does where the store keeps a write and its answer is lost, so that the write is answered `Unavailable` (local §2, §3, §4): the task reads the run again at most a minute later, wakes for each timer and each limit that the write set, as for one that was answered, and goes on from what was kept, with no server started again. Each such test plants `AnswerLost` at one write: a settlement, a limit's failure, a timer's firing, a step that sets a timer, one that opens an attempt, and a hand-out; and one plants a step that is not kept, which has the limits read no sooner.

use kept_live_runs::NotStepped;
use kept_runs::NotRead;
use kinegraph_runner::{Unavailable, observed};
use kinegraph_runner_local::NotAnswered;
use log::Level;
use runs::{BeatVerdict, RunId, SettleReply};

use crate::driver::{MOVES, asked, handed, is_live, ran, settled, take};
use crate::limits::{after, beat, made, timed};
use crate::plants::{Method, Plant};
use crate::said::{listen, said_with};
use crate::{Server, case, on_one_thread, shop};

/// Returns how many writes of `run` by `method` the tables of `server` keep.
fn kept(server: &Server, run: &RunId, method: Method) -> usize {
    (server.store.written().iter())
        .filter(|written| written.method == method && written.run == *run)
        .count()
}

/// Returns how many lines at `warn` the server said since `listen` that name `run` and its space, `shop`.
fn warned(run: &RunId) -> usize {
    let named = format!("the run {} of the space shop", run.0);
    (said_with(&named).into_iter())
        .filter(|(level, _)| *level == Level::Warn)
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
/// - the tables keep one settlement of the run;
/// - the server has said one line at `warn` that names the run and its space, and none before the first `settle`.
#[test]
fn a_settlement_kept_and_not_answered_is_taken_with_no_restart() {
    listen();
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
        assert_eq!(warned(&run), 0);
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
    assert_eq!(warned(&run), 1);
}

/// A failure that the engine makes of an attempt at its limit, and that was kept and not answered, is taken with no restart, and a worker's calls are served again.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents, its refund taking 300 seconds, is started and its attempt handed out at once; 90 seconds on, as its 90 seconds with no beat come, the tables keep the record of the failure that the engine makes of it, which is answered `Unavailable`; a worker takes then, and again a minute on.
///
/// Expected behavior:
/// - the first `take` is answered unavailable;
/// - a minute on, the run has gone on from one `attempt.lost`, recorded 90 seconds on, and asks for its second attempt;
/// - the second `take` is handed that attempt;
/// - the server has said one line at `warn` that names the run and its space, and none before the limit came.
#[test]
fn a_limit_s_failure_kept_and_not_answered_is_taken_with_no_restart() {
    listen();
    let server = timed(300);
    let at = server.now();
    let plant = Plant::AnswerLost;
    server.store.plant(Method::RecordSettled, 1, plant);
    on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &case("thin_big")).await;
        assert_eq!(handed(&runner).await.len(), 1);
        assert_eq!(warned(&run), 0);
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
        assert_eq!(warned(&run), 1);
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

/// Each timer that was set by a step that was kept and not answered fires at its own instant.
///
/// Scenario: apart, each the one run of its server: a run of the thin workflow with an order of 100 cents or less, whose first step sets a timer of 30 days, and one of the two waits, whose first step sets a timer of 30 seconds and one of 60; the tables keep that step, which is answered `Unavailable`; for each timer of that step in turn, the clock is moved to a second before its instant, and then to it; then the clock is moved to each instant at which the task says that it next wakes, no more often than the driver moves it for one run. Each of the two waits is followed by a wait of a second, so the one after the first fires between the two.
///
/// Expected behavior:
/// - of each timer of that step, a second before its instant the task next wakes at it and the timer has not fired, and at its instant it has;
/// - each run ends as its case says, its first step kept once.
#[test]
fn a_timer_set_by_a_step_kept_and_not_answered_fires() {
    let rows: [(&str, &[(u64, usize)]); 2] = [
        ("thin_small", &[(30 * 24 * 60 * 60, 1)]),
        ("two_waits", &[(30, 1), (60, 3)]),
    ];
    for (name, timers) in rows {
        let server = Server::new();
        let started = server.now();
        server.store.plant(Method::Step, 1, Plant::AnswerLost);
        let case = case(name);
        let run = on_one_thread(async {
            let (runner, _task) = server.going();
            let run = server.start(&runner, &case).await;
            let mut wake = runner.idle().await.unwrap();
            for &(seconds, fired) in timers {
                let fires = after(started, seconds);
                server.move_to(after(started, seconds - 1));
                wake = runner.idle().await.unwrap();
                assert_eq!(wake, Some(fires), "{name}: no timer wakes the task");
                let before = kept(&server, &run, Method::RecordFired);
                assert_eq!(before, fired - 1, "{name}");
                server.move_to(fires);
                wake = runner.idle().await.unwrap();
                assert_eq!(kept(&server, &run, Method::RecordFired), fired, "{name}");
            }
            for _ in 0..MOVES {
                let Some(at) = wake else { break };
                server.move_to(at);
                wake = runner.idle().await.unwrap();
            }
            run
        });
        let first = (server.store.written().into_iter())
            .filter(|written| written.taken.is_some_and(|taken| taken.get() == 1));
        assert_eq!(first.count(), 1, "{name}");
        assert!(!is_live(&server.record(&run)), "{name}: the run stands");
        assert_eq!(observed(&ran(&server, &run)), case.expected, "{name}");
    }
}

/// An attempt that was opened by a step that was kept and not answered, and that no worker takes in its wait, fails at the end of its wait, and is handed to no worker then.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents, its refund taking 10 seconds, is started; the tables keep its first step, which opens its attempt and is answered `Unavailable`; the clock is moved 10 seconds on, and a worker takes.
///
/// Expected behavior:
/// - the task next wakes 10 seconds after the step;
/// - the `take` is handed nothing;
/// - `attempt.no_worker` is recorded 10 seconds on, and the run asks for its second attempt.
#[test]
fn an_attempt_opened_by_a_step_kept_and_not_answered_fails_at_its_wait() {
    let server = timed(10);
    let at = server.now();
    server.store.plant(Method::Step, 1, Plant::AnswerLost);
    on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &case("thin_big")).await;
        let wake = runner.idle().await.unwrap();
        assert_eq!(wake, Some(after(at, 10)), "the wait wakes the task late");
        server.move_to(after(at, 10));
        assert_eq!(handed(&runner).await, []);
        let _ = runner.idle().await.unwrap();
        let failed = vec![("attempt.no_worker".to_owned(), after(at, 10))];
        assert_eq!(made(&server, &run), failed);
        assert_eq!(attempts(&server, &run), [1, 2]);
    });
}

/// A step that is not answered and that opens no attempt has the limits read no sooner, and the timers no sooner than the one that it sets, so that a store that does not serve the read of the limits a minute on does not stop the beats of an attempt of another run.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents, its refund taking 300 seconds, is started and its attempt handed out at once; 10 seconds on, a run of an order of 100 cents or less is started, whose first step, which sets a timer alone, the store does not serve; the worker beats its attempt 40 seconds on; from then on the store does not serve the next read of the limits; the clock is moved to 70 seconds on, a minute after the step, and the worker beats 71 seconds on.
///
/// Expected behavior:
/// - a minute after the step, the second run's step is made, and neither the limits nor the timers are read;
/// - each beat is answered `go_on`, and the engine makes no failure of the attempt.
#[test]
fn a_step_not_answered_that_opens_no_attempt_has_no_limit_read() {
    let server = timed(300);
    let at = server.now();
    on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &case("thin_big")).await;
        let job = handed(&runner).await.remove(0);
        server.move_to(after(at, 10));
        let step = server.store.calls(Method::Step) + 1;
        let plant = Plant::Stepped(NotStepped::Unavailable);
        server.store.plant(Method::Step, step, plant);
        let other = server.start(&runner, &case("thin_small")).await;
        let _ = runner.idle().await.unwrap();
        server.move_to(after(at, 40));
        let first = beat(&runner, &job.key, job.attempt).await;
        let reads = server.store.calls(Method::Limits);
        let timers = server.store.calls(Method::Timers);
        let plant = Plant::Unread(NotRead::Unavailable);
        server.store.plant(Method::Limits, reads + 1, plant);
        server.move_to(after(at, 70));
        let _ = runner.idle().await.unwrap();
        assert_eq!(kept(&server, &other, Method::Step), 1);
        assert_eq!(server.store.calls(Method::Limits), reads, "read sooner");
        assert_eq!(server.store.calls(Method::Timers), timers, "read sooner");
        server.move_to(after(at, 71));
        let second = beat(&runner, &job.key, job.attempt).await;
        assert_eq!(
            [first, second],
            [Ok(BeatVerdict::GoOn), Ok(BeatVerdict::GoOn)]
        );
        assert_eq!(made(&server, &run), Vec::new());
    });
}

/// An attempt whose hand-out was kept and not answered is lost on time, at its limit after the hand-out, though no worker holds it.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents, its refund taking 300 seconds, is stepped to its open attempt; a worker takes, and the tables keep the hand-out, which is answered `Unavailable`; the clock is moved a minute on, and then to the instant at which the task says that it next wakes.
///
/// Expected behavior:
/// - the `take` is answered unavailable;
/// - a minute on, nothing is recorded of the attempt, and the task next wakes 90 seconds after the hand-out;
/// - `attempt.lost` is recorded then, and the run asks for its second attempt;
/// - the server has said one line at `warn` that names the run and its space, and none before the `take`.
#[test]
fn an_attempt_whose_hand_out_was_kept_and_not_answered_is_lost_on_time() {
    listen();
    let server = timed(300);
    let at = server.now();
    server.store.plant(Method::HandOut, 1, Plant::AnswerLost);
    on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &case("thin_big")).await;
        let _ = runner.idle().await.unwrap();
        assert_eq!(warned(&run), 0);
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
        assert_eq!(warned(&run), 1);
    });
}
