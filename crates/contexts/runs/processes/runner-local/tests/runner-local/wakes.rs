// SPDX-License-Identifier: Apache-2.0
//! What the task waits for, what wakes it, and when it ends: the instant that `idle` gives, which is the earliest of the instants that `LocalRunner::idle`'s doc names, of which these tests hold three, the next timer's, the end of a held `take`'s wait and the instant at which an attempt that it asks for may start; a held `take`, answered once a step opens an attempt of its kinds; a held `read`, which a step or a hand-out of its run wakes; a `take` that its worker no longer waits for; and the end of the task, once every runner of it is dropped and it is idle.

use std::pin::pin;
use std::time::Duration;

use at_once::at_once;
use runs::{Instant, Read};
use serde_json::{Value, json};
use starting::read;
use tokio::task::yield_now;

use crate::driver::{handed, settle_each, take};
use crate::plants::Method;
use crate::{AT, Server, case, instant, on_one_thread, shop};

/// Returns the instant `seconds` after [`AT`].
fn after(seconds: f64) -> Instant {
    instant(AT).later_by(Duration::from_secs_f64(seconds))
}

/// `idle` gives the instant at which the task next wakes of itself, the earliest of the instants that its doc names, three of them here: the next timer's, the end of each held `take`'s wait and the instant at which an attempt that a held `take` asks for may start; none where it waits for its queue alone.
///
/// Scenario: on a server with no run, the task is asked when it is idle; then a run of the two waits is started, whose timers are 30 and 60 seconds on; on another server, a run of the thin workflow with an order of 100 cents or less, whose wait is 30 days, and a `take` held for a minute; on a third, a run whose refund fails twice, its first attempt handed out and failed, and a `take` held for a minute.
///
/// Expected behavior:
/// - with no run, none; with the two waits, the first timer's instant, 30 seconds on;
/// - with the wait of 30 days and the `take`, the end of the `take`'s wait, a minute on, and once the clock is moved there the `take` is handed nothing;
/// - with the failed attempt and the `take`, the instant at which the second attempt may start, 1.5 seconds on, and once the clock is moved there the `take` is handed it.
#[test]
fn idle_gives_the_instant_at_which_the_task_next_wakes() {
    let empty = Server::new();
    let (none, timers) = on_one_thread(async {
        let (runner, _task) = empty.going();
        let none = runner.idle().await.unwrap();
        let _ = empty.start(&runner, &case("two_waits")).await;
        (none, runner.idle().await.unwrap())
    });
    assert_eq!((none, timers), (None, Some(after(30.0))));
    let waiting = Server::new();
    on_one_thread(async {
        let (runner, _task) = waiting.going();
        let _ = waiting.start(&runner, &case("thin_small")).await;
        let mut asked = pin!(runner.take(&shop(), &take(Some(60))));
        let wake = runner.idle().await.unwrap();
        assert_eq!(wake, Some(after(60.0)));
        assert!(at_once(asked.as_mut()).is_none());
        waiting.move_to(wake.unwrap());
        let _ = runner.idle().await.unwrap();
        assert_eq!(
            at_once(asked.as_mut()).map(|reply| reply.unwrap().jobs.len()),
            Some(0)
        );
    });
    let retried = Server::new();
    on_one_thread(async {
        let (runner, _task) = retried.going();
        let thin_retried = case("thin_retried");
        let _ = retried.start(&runner, &thin_retried).await;
        settle_each(&runner, &thin_retried, &handed(&runner).await).await;
        let mut asked = pin!(runner.take(&shop(), &take(Some(60))));
        let wake = runner.idle().await.unwrap();
        assert_eq!(wake, Some(after(1.5)));
        retried.move_to(wake.unwrap());
        let _ = runner.idle().await.unwrap();
        let jobs = at_once(asked.as_mut()).unwrap().unwrap().jobs;
        assert_eq!(
            jobs.iter().map(|job| job.attempt.get()).collect::<Vec<_>>(),
            [2]
        );
    });
}

/// A held `take` is answered once a step opens an attempt of its kinds, with no move of the clock.
///
/// Scenario: a worker's `take` is held for a minute on a server with no run; then a run of the thin workflow with an order of more than 100 cents is started.
///
/// Expected behavior:
/// - before the start, the `take` is held; once the task is idle after it, the `take` is handed the run's attempt, with the clock where it stood.
#[test]
fn a_held_take_is_answered_once_a_step_opens_an_attempt_of_its_kinds() {
    let server = Server::new();
    on_one_thread(async {
        let (runner, _task) = server.going();
        let mut asked = pin!(runner.take(&shop(), &take(Some(60))));
        let _ = runner.idle().await.unwrap();
        assert!(at_once(asked.as_mut()).is_none());
        let run = server.start(&runner, &case("thin_big")).await;
        let _ = runner.idle().await.unwrap();
        let jobs = at_once(asked.as_mut()).unwrap().unwrap().jobs;
        let runs: Vec<_> = jobs.iter().map(crate::jobs::run_of).collect();
        assert_eq!(runs, [&run]);
        assert_eq!(server.now(), instant(AT));
    });
}

/// A held `read` of a run is answered once the task keeps a write of its record past the number that it holds: a hand-out's, and a step's.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is stepped to its open attempt; a `read` of its record after its number, held for a minute, is asked; then a worker takes the attempt; a second `read`, after the number that the first was answered with, is asked; then the worker settles the attempt with its success.
///
/// Expected behavior:
/// - the first `read` is held until the hand-out, and is then answered with the record at the next number;
/// - the second is held until the step that takes the settlement, and is then answered with the record at the number after that, with the clock where it stood.
#[test]
fn a_held_read_is_answered_once_a_write_of_its_run_is_kept() {
    let server = Server::new();
    on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &case("thin_big")).await;
        let _ = runner.idle().await.unwrap();
        let number = server.record(&run).number.get();
        let body: Read =
            serde_json::from_value(json!({"run": run, "after": number, "wait_seconds": 60}))
                .unwrap();
        let space = shop();
        let mut held = pin!(read(
            &*server.store,
            &server.waiters,
            &*server.clock,
            &space,
            &body
        ));
        assert!(at_once(held.as_mut()).is_none());
        let jobs = handed(&runner).await;
        assert_eq!(jobs.len(), 1);
        let text = at_once(held.as_mut()).unwrap().unwrap();
        let answered: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(answered["number"], json!(number + 1));
        let body: Read =
            serde_json::from_value(json!({"run": run, "after": number + 1, "wait_seconds": 60}))
                .unwrap();
        let mut held = pin!(read(
            &*server.store,
            &server.waiters,
            &*server.clock,
            &space,
            &body
        ));
        assert!(at_once(held.as_mut()).is_none());
        settle_each(&runner, &case("thin_big"), &jobs).await;
        let _ = runner.idle().await.unwrap();
        let text = at_once(held.as_mut()).unwrap().unwrap();
        let answered: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(answered["number"], json!(number + 2));
        assert_eq!(server.now(), instant(AT));
    });
}

/// The task ends once every runner of it is dropped and it is idle, a timer still to come.
///
/// Scenario: a run of the two waits is started, whose first timer is 30 seconds on; the runner is cloned, and once the task is idle both are dropped, and the test gives the thread back to the runtime as many as ten times.
///
/// Expected behavior:
/// - the task's handle has ended, and the run's first timer is not fired.
#[test]
fn the_task_ends_once_every_runner_is_dropped_and_it_is_idle() {
    let server = Server::new();
    on_one_thread(async {
        let (runner, task) = server.going();
        let _ = server.start(&runner, &case("two_waits")).await;
        let other = runner.clone();
        assert_eq!(other.idle().await.unwrap(), Some(after(30.0)));
        drop((runner, other));
        for _ in 0..10 {
            if task.is_finished() {
                break;
            }
            yield_now().await;
        }
        assert!(task.is_finished());
        assert_eq!(task.await.ok(), Some(()));
    });
    let fired = (server.store.written().into_iter())
        .filter(|written| written.method == Method::RecordFired);
    assert_eq!(fired.count(), 0);
}

/// A `take` that its worker no longer waits for, as its future was dropped before the task read it, hands out nothing; a later `take` is handed the attempt.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is stepped to its open attempt; a `take` is polled once, which puts it on the task's queue, and dropped before the task goes on; then a worker takes again.
///
/// Expected behavior:
/// - the second `take` is handed the attempt, and the tables keep one hand-out.
#[test]
fn a_take_dropped_before_the_task_reads_it_hands_out_nothing() {
    let server = Server::new();
    let jobs = on_one_thread(async {
        let (runner, _task) = server.going();
        let _ = server.start(&runner, &case("thin_big")).await;
        let _ = runner.idle().await.unwrap();
        {
            let mut asked = pin!(runner.take(&shop(), &take(None)));
            assert!(at_once(asked.as_mut()).is_none());
        }
        handed(&runner).await
    });
    assert_eq!(jobs.len(), 1);
    let handed_out =
        (server.store.written().into_iter()).filter(|written| written.method == Method::HandOut);
    assert_eq!(handed_out.count(), 1);
}
