// SPDX-License-Identifier: Apache-2.0
//! What the task does where the store refuses a write of a run or does not serve a call: a step refused as not the next or as made from another record is made again from what the store holds, one refused because the run ended drops the run, a hand-out that is refused is left out of the reply, and a call that the store does not serve is made again at most a minute later.

use std::sync::Arc;
use std::time::Duration;

use kept_live_runs::{NotFired, NotHandedOut, NotStepped};
use kept_runs::NotRead;
use kinegraph_runner_local::TRIED_AGAIN;
use log::Level;
use runs::{Instant, RunId};

use crate::driver::{handed, is_live};
use crate::keeping_deployments::{Fault, Keeping};
use crate::kept::Store;
use crate::limits::{after, timed, warned};
use crate::plants::{Method, Plant};
use crate::said::{listen, said_with};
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
        server.store.plant(Method::Step, 1, Plant::Stepped(refused));
        let jobs = on_one_thread(async {
            let (runner, _task) = server.going();
            let _ = server.start(&runner, &case("thin_big")).await;
            handed(&runner).await
        });
        assert_eq!(server.store.calls(Method::Parts), 2, "{refused:?}");
        assert_eq!(server.store.calls(Method::Step), 2, "{refused:?}");
        let steps =
            (server.store.written().into_iter()).filter(|written| written.method == Method::Step);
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
        .plant(Method::Step, 1, Plant::Stepped(NotStepped::Ended));
    let (wake, jobs) = on_one_thread(async {
        let (runner, _task) = server.going();
        let _ = server.start(&runner, &case("thin_big")).await;
        (runner.idle().await.unwrap(), handed(&runner).await)
    });
    assert_eq!(wake, None);
    assert_eq!(server.store.calls(Method::Step), 1);
    assert_eq!(server.store.written(), []);
    assert_eq!(jobs, []);
}

/// A hand-out that the store refuses is left out of the reply, and the attempt is handed out by a later `take`.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents, its refund taking 300 seconds, is stepped to its open attempt; the store refuses its hand-out, once with each of `ended`, `not_waiting` and `other_record`; and a worker takes twice, with no wait.
///
/// Expected behavior:
/// - the first `take` is handed nothing, and the second is handed the attempt;
/// - after the first, the task next wakes at the end of the attempt's wait, 300 seconds on, and not 90 seconds on, where the limit of a hand-out would come.
#[test]
fn a_hand_out_that_the_store_refuses_is_left_out_of_the_reply() {
    let refusals = [
        NotHandedOut::Ended,
        NotHandedOut::NotWaiting,
        NotHandedOut::OtherRecord,
    ];
    for refused in refusals {
        let server = timed(300);
        let wait = after(server.now(), 300);
        server
            .store
            .plant(Method::HandOut, 1, Plant::HandedOut(refused));
        let (first, wake, second) = on_one_thread(async {
            let (runner, _task) = server.going();
            let _ = server.start(&runner, &case("thin_big")).await;
            let first = handed(&runner).await;
            let wake = runner.idle().await.unwrap();
            (first, wake, handed(&runner).await)
        });
        assert_eq!(wake, Some(wait), "{refused:?}");
        assert!(first.is_empty(), "{refused:?}");
        assert_eq!(second.len(), 1, "{refused:?}");
    }
}

/// A read or a write that the store does not serve is made again at most a minute later.
///
/// Scenario: a run of the two waits is started, which sets its timers 30 and 60 seconds on, and the clock is moved to the first, and then to when the task next wakes; the store does not serve, once each: the run's first step; the read of the timers that came; and the first timer's firing. Then a run of the thin workflow with an order of more than 100 cents, its refund taking 300 seconds, whose first step the store did not serve, and a second server that starts over the store, which does not serve, once each: its read of the live runs; its read of the run's record; and its read of the deployments, at every call, after which a third server starts over the store with them served. Then two such runs, the second started 30 seconds after the first, the store not serving the first step of each.
///
/// Expected behavior:
/// - of each of the three, the task first wakes at the first timer's instant, 30 seconds on, of the step too, which the store may have kept;
/// - of the step, which was not kept, it finds no timer there and next wakes a minute after the step's refusal, and then makes it and fires the two timers that it sets, whose instants have come by then;
/// - of the read of the timers, it next wakes a minute after the refusal, and then fires both;
/// - of the firing, it next wakes at the second timer's instant, which is earlier, and then fires both;
/// - of the live runs and of the record, the second server next wakes a minute after it starts, and then steps the run; of the deployments, it next wakes a minute after it starts, steps nothing and says nothing at `error`, and the third server steps the run;
/// - of the two runs, the task next wakes a minute after the first refusal, not after the second, and then steps the first run.
#[test]
fn a_call_that_the_store_does_not_serve_is_made_again_at_most_a_minute_later() {
    let at = |seconds| crate::instant(crate::AT).later_by(Duration::from_secs(seconds));
    let again = TRIED_AGAIN.as_secs();
    let rows: [(Method, u32, Plant, Instant); 3] = [
        (
            Method::Step,
            1,
            Plant::Stepped(NotStepped::Unavailable),
            at(again),
        ),
        (
            Method::Timers,
            2,
            Plant::Unread(NotRead::Unavailable),
            at(30 + again),
        ),
        (
            Method::RecordFired,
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
            let first = runner.idle().await.unwrap();
            assert_eq!(first, Some(at(30)), "{method:?}");
            server.move_to(at(30));
            let wake = runner.idle().await.unwrap();
            server.move_to(wake.unwrap());
            let _ = runner.idle().await.unwrap();
            let written = server.store.written();
            let fired = written
                .iter()
                .filter(|written| written.method == Method::RecordFired);
            (wake, fired.count())
        });
        assert_eq!(wake, Some(expected), "{method:?}");
        let steps =
            (server.store.written().into_iter()).filter(|written| written.method == Method::Step);
        assert!(steps.count() >= 1, "{method:?}");
        assert_eq!(fired, 2, "{method:?}");
    }
    starting_unserved();
    unserved_deployments();
    two_refusals();
}

/// A timer whose firing the store does not serve, and does not keep, fires a minute later, where no other timer is set.
///
/// Scenario: a run of the thin workflow with an order of 100 cents or less waits on its one timer; the clock is moved to its instant, where the store does not serve its firing; then the clock is moved to when the task next wakes.
///
/// Expected behavior:
/// - at the timer's instant no firing is kept, and the task next wakes a minute on;
/// - the timer's firing is kept then, and the run has ended.
#[test]
fn a_timer_whose_firing_is_not_served_fires_a_minute_later() {
    let server = Server::new();
    let plant = Plant::Fired(NotFired::Unavailable);
    server.store.plant(Method::RecordFired, 1, plant);
    let fired = || {
        (server.store.written().iter())
            .filter(|written| written.method == Method::RecordFired)
            .count()
    };
    let run = on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &case("thin_small")).await;
        let timer = runner.idle().await.unwrap().unwrap();
        server.move_to(timer);
        let wake = runner.idle().await.unwrap();
        let again = timer.later_by(TRIED_AGAIN);
        assert_eq!((wake, fired()), (Some(again), 0));
        server.move_to(again);
        let _ = runner.idle().await.unwrap();
        run
    });
    assert_eq!(fired(), 1);
    assert!(!is_live(&server.record(&run)));
}

/// Each run that is not served is said once for each time that it waits to be read again, whichever other run waits at the same time.
///
/// Scenario: two runs of the thin workflow with an order of more than 100 cents, their refund taking 300 seconds, are started at one instant, and the store does not serve the first step of either; a minute on, as the task makes each again, the store does not serve it again.
///
/// Expected behavior:
/// - after the first steps, one line at `warn` names each run;
/// - a minute on, two lines name each.
#[test]
fn each_run_that_is_not_served_is_said_once_for_each_wait() {
    listen();
    let server = timed(300);
    let at = server.now();
    for number in 1..=4 {
        let plant = Plant::Stepped(NotStepped::Unavailable);
        server.store.plant(Method::Step, number, plant);
    }
    on_one_thread(async {
        let (runner, _task) = server.going();
        let thin = case("thin_big");
        let one = server.start(&runner, &thin).await;
        let other = server.start(&runner, &thin).await;
        let _ = runner.idle().await.unwrap();
        assert_eq!([warned(&one), warned(&other)], [1, 1]);
        server.move_to(after(at, 60));
        let _ = runner.idle().await.unwrap();
        assert_eq!([warned(&one), warned(&other)], [2, 2]);
    });
}

/// Returns a server whose store holds a run of the thin workflow with an order of more than 100 cents, its refund taking 300 seconds, started at [`crate::AT`], whose first step it did not serve, and the run's id: the wait of the attempt that the step opens comes after each instant to which these tests move the clock.
fn unstepped() -> (Server, RunId) {
    let first = timed(300);
    let plant = Plant::Stepped(NotStepped::Unavailable);
    first.store.plant(Method::Step, 1, plant);
    let run = on_one_thread(async {
        let (runner, _task) = first.going();
        let run = first.start(&runner, &case("thin_big")).await;
        let _ = runner.idle().await.unwrap();
        run
    });
    (first, run)
}

/// Returns how many steps of `run` the tables of `server` keep.
fn steps_of(server: &Server, run: &RunId) -> usize {
    (server.store.written().iter())
        .filter(|written| written.method == Method::Step && written.run == *run)
        .count()
}

/// Returns when the task of `server` next wakes once it is idle, and, the clock moved there, how many steps of `run` the tables then keep.
fn woken(server: &Server, run: &RunId) -> (Option<Instant>, usize) {
    on_one_thread(async {
        let (runner, _task) = server.going();
        let wake = runner.idle().await.unwrap();
        if let Some(wake) = wake {
            server.move_to(wake);
            let _ = runner.idle().await.unwrap();
        }
        (wake, steps_of(server, run))
    })
}

/// A second server whose store does not serve its read of the live runs, or of the run's record, wakes a minute after it starts and steps the run.
fn starting_unserved() {
    let plants = [
        (Method::Live, Plant::Unread(NotRead::Unavailable)),
        (Method::Parts, Plant::Unread(NotRead::Unavailable)),
    ];
    for (method, plant) in plants {
        let (first, run) = unstepped();
        let second = first.again();
        second.store.plant(method, 1, plant);
        let at = second.now().later_by(TRIED_AGAIN);
        assert_eq!(woken(&second, &run), (Some(at), 1), "{method:?}");
    }
}

/// A second server that is not served the deployments wakes a minute after it starts, steps nothing and says nothing at `error`, so sets nothing aside; a third, served them, steps the run.
fn unserved_deployments() {
    listen();
    let (first, run) = unstepped();
    let second = Server {
        deployments: Arc::new(Keeping::with(Fault::Unavailable)),
        ..first.again()
    };
    let at = second.now().later_by(TRIED_AGAIN);
    let wake = on_one_thread(async {
        let (runner, _task) = second.going();
        runner.idle().await.unwrap()
    });
    assert_eq!((wake, steps_of(&first, &run)), (Some(at), 0));
    let errors = (said_with(&run.0).into_iter()).filter(|(level, _)| *level == Level::Error);
    assert_eq!(errors.count(), 0);
    let third = first.again();
    on_one_thread(async {
        let (runner, _task) = third.going();
        let _ = runner.idle().await.unwrap();
    });
    assert_eq!(steps_of(&third, &run), 1);
}

/// Of two runs whose first steps the store does not serve, 30 seconds apart, the task next wakes a minute after the first refusal, and steps the first run then. Their refund takes 300 seconds, so that the wait of the first's attempt has not come then.
fn two_refusals() {
    let server = timed(300);
    for number in [1, 2] {
        let plant = Plant::Stepped(NotStepped::Unavailable);
        server.store.plant(Method::Step, number, plant);
    }
    let thin = case("thin_big");
    let at = server.now().later_by(TRIED_AGAIN);
    let (wake, run) = on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &thin).await;
        let _ = runner.idle().await.unwrap();
        server.move_to(server.now().later_by(Duration::from_secs(30)));
        let _ = server.start(&runner, &thin).await;
        let wake = runner.idle().await.unwrap();
        server.move_to(at);
        let _ = runner.idle().await.unwrap();
        (wake, run)
    });
    assert_eq!((wake, steps_of(&server, &run)), (Some(at), 1));
}
