// SPDX-License-Identifier: Apache-2.0
//! What the task does where the store keeps a write and its answer is lost, so that the write is answered `Unavailable` (local §2, §3, §4): the task reads the run again at most a minute later, wakes for each timer and each limit that the write set, as for one that was answered, and goes on from what was kept, with no server started again. Each such test plants `AnswerLost` at one write: a settlement, a limit's failure, a timer's firing, a step that sets a timer, one that opens an attempt, and a hand-out; and one plants a step that is not kept, which has the limits read no sooner. One holds what is said of a first step that comes late, where its answer is given and where it is lost. Two more plant a step that is not kept and a read of the limits that is not served, at the end of the wait of the attempt that the step would have opened: the worker's calls are served as soon as the store serves again.

use kept_live_runs::{NotBeaten, NotStepped};
use kept_runs::NotRead;
use kinegraph_runner::{Unavailable, observed};
use kinegraph_runner_local::NotAnswered;
use log::Level;
use runs::{BeatVerdict, RunId, SettleReply};

use crate::driver::{MOVES, asked, handed, is_live, ran, settled, take};
use crate::limits::{after, beat, made, make_live, timed, warned};
use crate::plants::{Method, Plant};
use crate::said::{listen, said_with};
use crate::{Server, case, on_one_thread, shop};

/// A call of a worker.
#[derive(Clone, Copy, Debug)]
enum Call {
    /// A `take` with no wait.
    Take,
    /// A `beat`.
    Beat,
    /// A `settle`.
    Settle,
}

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
/// Scenario: a run of the thin workflow with an order of more than 100 cents, its refund taking 300 seconds, is started and its attempt handed out at once; 90 seconds on, as its 90 seconds with no beat come, the tables keep the record of the failure that the engine makes of it, which is answered `Unavailable`; a worker takes then, once the store serves, and again a minute on.
///
/// Expected behavior:
/// - the first `take` is handed nothing, since it reads the limits again and finds the attempt ended, and the run's next step is not made;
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
        assert_eq!(handed(&runner).await, []);
        assert_eq!(attempts(&server, &run), [1]);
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

/// A first step that is kept more than a minute after its run's start is said to be late, once, where the store answers that it kept it; where that answer is lost, that is not said, then or after, but that the store did not serve a call for the run (local §6).
///
/// Scenario: apart, each the one run of its server: a run of the thin workflow with an order of 100 cents or less is started, and the store neither keeps nor serves its first step; the clock is moved 90 seconds on, where the step is made again and the store keeps it, which the store answers on the first server, and which is answered `Unavailable` on the second; then the clock is moved 90 seconds on again.
///
/// Expected behavior:
/// - on each server the tables keep the run's first step once; the first reads what it needs for a step of the run twice, and the second once more, 180 seconds on;
/// - of the run the first says two lines, each at `warn` and with its space: that the store did not serve a call for it, and that it took its first step 90 seconds after its start;
/// - the second says the first of these twice, and nothing else of the run.
#[test]
fn a_late_first_step_is_said_where_the_store_answers_that_it_kept_it_and_there_alone() {
    listen();
    let [answered, lost] = [None, Some(Plant::AnswerLost)].map(|second| {
        let server = Server::new();
        let at = server.now();
        let first = Plant::Stepped(NotStepped::Unavailable);
        server.store.plant(Method::Step, 1, first);
        if let Some(plant) = second {
            server.store.plant(Method::Step, 2, plant);
        }
        let run = on_one_thread(async {
            let (runner, _task) = server.going();
            let run = server.start(&runner, &case("thin_small")).await;
            for seconds in [0, 90, 180] {
                server.move_to(after(at, seconds));
                let _ = runner.idle().await.unwrap();
            }
            run
        });
        let steps = kept(&server, &run, Method::Step);
        let said: Vec<(Level, String)> = (said_with(&run.0).into_iter())
            .map(|(level, line)| (level, line.replace(&run.0, "<run>")))
            .collect();
        (steps, server.store.calls(Method::Occurrences), said)
    });
    let unserved = "the store, or what keeps the deployments, did not serve a call for the run <run> of the space shop: the run is read again";
    let late = "the run <run> of the space shop took its first step 90 seconds after its start";
    let [unserved, late] = [unserved, late].map(|line| (Level::Warn, line.to_owned()));
    assert_eq!(answered, (1, 2, vec![unserved.clone(), late]));
    assert_eq!(lost, (1, 3, vec![unserved.clone(), unserved]));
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

/// An attempt whose worker beats it outlives a minute in which the store serves nothing, though a step of another run, which would open an attempt, was not served as that minute began: once the store serves, each beat is taken.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents, its refund taking 300 seconds, is started and its attempt handed out at once; its worker beats it 4 seconds on, then every 10 seconds from 14 seconds on to 64, and from 67 seconds on to 127; the store serves nothing from 5 seconds on until after 65: not the first step of a second run, started 5 seconds on, whose attempt would wait 60 seconds, nor a beat, nor the read of the limits at the end of that wait, nor the second run's record, read again at the same instant.
///
/// Expected behavior:
/// - the beats while the store serves nothing are each answered unavailable, and the limits are read once in that time, 65 seconds on;
/// - each beat from 67 seconds on to 127 is answered `go_on`, and the engine makes no failure of the first run's attempt.
#[test]
fn an_attempt_outlives_a_minute_in_which_the_store_serves_nothing() {
    let server = timed(300);
    let at = server.now();
    let unread = || Plant::Unread(NotRead::Unavailable);
    on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &case("thin_big")).await;
        let job = handed(&runner).await.remove(0);
        server.move_to(after(at, 4));
        let first = beat(&runner, &job.key, job.attempt).await;
        assert_eq!(first, Ok(BeatVerdict::GoOn));
        make_live(&server, 60);
        server.move_to(after(at, 5));
        let step = server.store.calls(Method::Step) + 1;
        let plant = Plant::Stepped(NotStepped::Unavailable);
        server.store.plant(Method::Step, step, plant);
        let _ = server.start(&runner, &case("thin_big")).await;
        let _ = runner.idle().await.unwrap();
        for seconds in (14..=64).step_by(10) {
            let number = server.store.calls(Method::Beat) + 1;
            let plant = Plant::Beaten(NotBeaten::Unavailable);
            server.store.plant(Method::Beat, number, plant);
            server.move_to(after(at, seconds));
            let away = beat(&runner, &job.key, job.attempt).await;
            assert_eq!(away, Err(NotAnswered::Unavailable), "{seconds}");
        }
        let reads = server.store.calls(Method::Limits);
        server.store.plant(Method::Limits, reads + 1, unread());
        let parts = server.store.calls(Method::Parts);
        server.store.plant(Method::Parts, parts + 1, unread());
        server.move_to(after(at, 65));
        let _ = runner.idle().await.unwrap();
        assert_eq!(server.store.calls(Method::Limits), reads + 1);
        for seconds in (67..=127).step_by(10) {
            server.move_to(after(at, seconds));
            let beaten = beat(&runner, &job.key, job.attempt).await;
            assert_eq!(beaten, Ok(BeatVerdict::GoOn), "{seconds}");
        }
        assert_eq!(made(&server, &run), Vec::new());
    });
}

/// A worker's first call once the store serves is served, be it a `take`, a `beat` or a `settle`, after a read of the limits that was not served, at the end of the wait of an attempt that a step that was not served would have opened.
///
/// Scenario: apart for each of the three calls, a run of the thin workflow with an order of more than 100 cents, its refund taking 300 seconds, is started and its attempt handed out at once, and beaten 24 seconds on; the store does not serve the first step of a second run, started 25 seconds on, whose attempt would wait 10 seconds, nor the read of the limits 35 seconds on; a second later the worker makes the call.
///
/// Expected behavior:
/// - the `take` is answered with no job, the `beat` with `go_on`, and the `settle` with `accepted`;
/// - the limits are read once more, at that call.
#[test]
fn a_worker_s_call_is_served_once_the_store_serves_the_limits_again() {
    for call in [Call::Take, Call::Beat, Call::Settle] {
        let server = timed(300);
        let at = server.now();
        let big = case("thin_big");
        on_one_thread(async {
            let (runner, _task) = server.going();
            let _ = server.start(&runner, &big).await;
            let job = handed(&runner).await.remove(0);
            server.move_to(after(at, 24));
            let first = beat(&runner, &job.key, job.attempt).await;
            assert_eq!(first, Ok(BeatVerdict::GoOn));
            make_live(&server, 10);
            server.move_to(after(at, 25));
            let step = server.store.calls(Method::Step) + 1;
            let plant = Plant::Stepped(NotStepped::Unavailable);
            server.store.plant(Method::Step, step, plant);
            let _ = server.start(&runner, &big).await;
            let _ = runner.idle().await.unwrap();
            let read = server.store.calls(Method::Limits) + 1;
            let plant = Plant::Unread(NotRead::Unavailable);
            server.store.plant(Method::Limits, read, plant);
            server.move_to(after(at, 35));
            let _ = runner.idle().await.unwrap();
            assert_eq!(server.store.calls(Method::Limits), read);
            server.move_to(after(at, 36));
            match call {
                Call::Take => {
                    let reply = runner.take(&shop(), &take(None)).await;
                    assert_eq!(reply.map(|reply| reply.jobs), Ok(Vec::new()));
                }
                Call::Beat => {
                    let verdict = beat(&runner, &job.key, job.attempt).await;
                    assert_eq!(verdict, Ok(BeatVerdict::GoOn));
                }
                Call::Settle => {
                    let body = settled(&big, &job).unwrap();
                    let answer = runner.settle(&shop(), &body).await;
                    assert_eq!(answer, Ok(SettleReply::Accepted));
                }
            }
            assert_eq!(server.store.calls(Method::Limits), read + 1);
        });
    }
}
