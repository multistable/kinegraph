// SPDX-License-Identifier: Apache-2.0
//! The order in which the task goes on with runs (local §2): one step of a run at a time, the run then at the back of the queue, so that two runs go on in turn; what comes at one instant, an attempt's limit before a timer; as many runs as it holds in memory and more; and the thread given back to the runtime after each thing that it does.

use std::future::poll_fn;
use std::num::NonZeroU64;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::Poll;
use std::time::Duration;

use kept_live_runs::KeptLiveRuns;
use kinegraph_runner::{Case, Runner};
use kinegraph_runner_local::RUNS_HELD;
use runs::RunId;
use runs::record::Status;
use serde_json::json;

use crate::driver::{handed, settle_each, take_of};
use crate::kept::{Over, Store};
use crate::limits::{after, made};
use crate::plants::Method;
use crate::{Server, case, on_one_thread, revision, shop};

/// Returns the number `number` of an occurrence.
fn number(number: u64) -> NonZeroU64 {
    NonZeroU64::new(number).unwrap()
}

/// Two runs whose occurrences are recorded at once go on one step at a time, in turn, each in the order of its occurrences, and a run that the runner is asked again to carry out is in the queue once.
///
/// Scenario: two runs of the two waits are started before the task first goes on, and each is stepped once; then the clock is moved a minute on, so that both timers of each come at once, and the runner is asked twice to carry out the run stepped first, before the task records the four firings, in the order of their instants.
///
/// Expected behavior:
/// - the steps that the tables keep take, in their order, one run's `started`, the other's, the one run's second occurrence, the other's, the one run's third and the other's: a run's next step waits behind the other run's.
#[test]
fn two_runs_whose_occurrences_come_at_once_go_on_in_turn() {
    two_runs_go_on_in_turn(&Over::Sqlite);
}

/// Holds the runner to going on with two runs in turn, on a server whose store `over` gives.
pub(crate) fn two_runs_go_on_in_turn(over: &Over<'_>) {
    let server = Server::over(over.store());
    let steps = || -> Vec<(RunId, NonZeroU64)> {
        (server.store.written().into_iter())
            .filter(|written| written.method == Method::Step)
            .map(|written| (written.run, written.taken.unwrap()))
            .collect()
    };
    let (one, other) = over.run(async {
        let (runner, _task) = server.going();
        let two_waits = case("two_waits");
        let first = server.start(&runner, &two_waits).await;
        let second = server.start(&runner, &two_waits).await;
        let _ = runner.idle().await.unwrap();
        let (one, other) = if steps()[0].0 == first {
            (first, second)
        } else {
            (second, first)
        };
        server.move_to(server.now().later_by(Duration::from_secs(60)));
        for _ in 0..2 {
            runner.carry_out(&shop(), &one).await.unwrap();
        }
        let _ = runner.idle().await.unwrap();
        (one, other)
    });
    let expected: Vec<(RunId, NonZeroU64)> = [1, 2, 3]
        .into_iter()
        .flat_map(|at| [(one.clone(), number(at)), (other.clone(), number(at))])
        .collect();
    assert_eq!(steps().into_iter().take(6).collect::<Vec<_>>(), expected);
}

/// A start, and after it `hold`, a wait of a minute, and `refund`, which a worker has a minute to take.
const AT_ONE_INSTANT: &str = r#"{
  "kinegraph": 1,
  "name": "at-one-instant",
  "nodes": [
    {"id": "start", "kind": "on_start@1"},
    {"id": "hold", "kind": "wait@1", "with": {"duration_seconds": 60}},
    {"id": "refund", "kind": "shop.refund@1", "with": {"order_id": "o1"}, "timeout_seconds": 60}
  ],
  "edges": [{"from": "start", "to": "hold"}, {"from": "start", "to": "refund"}]
}"#;

/// Of what comes at one instant, the limits of attempts are settled first, and then the timers fire.
///
/// Scenario: a run of [`AT_ONE_INSTANT`] is started, and no worker takes its refund; the clock is moved a minute on, where the attempt's wait for a worker ends and the run's own wait too.
///
/// Expected behavior:
/// - the run's occurrences are its `started`, and then, both recorded at that instant, the `attempt_settled` and the `timer_fired`, in that order;
/// - what settled the attempt is the failure that the engine makes at its limit, `attempt.no_worker`.
#[test]
fn a_limit_is_settled_before_a_timer_of_its_instant_fires() {
    let server = Server::new();
    let both = Case {
        name: "at_one_instant",
        document: AT_ONE_INSTANT,
        // Its settlements and what it expects are those of `thin_big`, and nothing here reads them.
        ..case("thin_big")
    };
    server.deployments.deploy(&shop(), &[revision(&both)]);
    let started = server.now();
    let came = after(started, 60);
    on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &both).await;
        let _ = runner.idle().await.unwrap();
        server.move_to(came);
        let _ = runner.idle().await.unwrap();
        let kept = server.store.tables().occurrences(&shop(), &run).await;
        let recorded: Vec<_> = (kept.unwrap().recorded.into_iter())
            .map(|recorded| (json!(recorded.occurrence)["occurrence"].take(), recorded.at))
            .collect();
        assert_eq!(
            recorded,
            [
                (json!("started"), started),
                (json!("attempt_settled"), came),
                (json!("timer_fired"), came),
            ]
        );
        let failed = vec![("attempt.no_worker".to_owned(), came)];
        assert_eq!(made(&server, &run), failed);
    });
}

/// A run that the runner is asked to carry out again is in the queue once, and each of its occurrences is taken by one step.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is started, and the runner is asked twice more to carry it out before its first step, and once more after it; its attempt is then handed out and settled with its success.
///
/// Expected behavior:
/// - the steps that the tables keep of the run take its occurrences 1 and 2, once each, and the run completes.
#[test]
fn a_run_carried_out_again_is_stepped_once_for_each_occurrence() {
    let server = Server::new();
    let big = case("thin_big");
    let run = on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &big).await;
        for _ in 0..2 {
            runner.carry_out(&shop(), &run).await.unwrap();
        }
        let _ = runner.idle().await.unwrap();
        runner.carry_out(&shop(), &run).await.unwrap();
        settle_each(&runner, &big, &handed(&runner).await).await;
        let _ = runner.idle().await.unwrap();
        run
    });
    let taken: Vec<NonZeroU64> = (server.store.written().into_iter())
        .filter(|written| written.method == Method::Step && written.run == run)
        .filter_map(|written| written.taken)
        .collect();
    assert_eq!(taken, [number(1), number(2)]);
    assert!(matches!(
        server.record(&run).run.status,
        Status::Completed {
            output: _,
            ended_at: _
        }
    ));
}

/// The task goes on with more runs than it holds in memory, and a hand-out of a run that it does not hold reads the run's record alone.
///
/// Scenario: one run more than [`RUNS_HELD`] of the thin workflow with an order of more than 100 cents is started, the first a second before the others, and each is stepped to its open attempt, so that the first run started is no longer held; a worker's `take` of one job is answered, and then each job of every run is handed out and settled with its success.
///
/// Expected behavior:
/// - the first `take` is handed the first run's attempt, which has been able to start for longest, with one read of the run's record's parts and none of its occurrences;
/// - every run then completes.
#[test]
fn the_task_goes_on_with_more_runs_than_it_holds() {
    let server = Server::new();
    let big = case("thin_big");
    on_one_thread(async {
        let (runner, _task) = server.going();
        let mut started = vec![server.start(&runner, &big).await];
        server.move_to(server.now().later_by(Duration::from_secs(1)));
        for _ in 0..RUNS_HELD.get() {
            started.push(server.start(&runner, &big).await);
        }
        let _ = runner.idle().await.unwrap();
        let (parts, occurrences) = (
            server.store.calls(Method::Parts),
            server.store.calls(Method::Occurrences),
        );
        let jobs = runner.take(&shop(), &take_of(None, 1)).await.unwrap().jobs;
        let runs: Vec<&RunId> = (jobs.iter()).map(crate::jobs::run_of).collect();
        assert_eq!(runs, vec![&started[0]]);
        assert_eq!(server.store.calls(Method::Parts), parts + 1);
        assert_eq!(server.store.calls(Method::Occurrences), occurrences);
        settle_each(&runner, &big, &jobs).await;
        loop {
            let jobs = handed(&runner).await;
            if jobs.is_empty() {
                break;
            }
            settle_each(&runner, &big, &jobs).await;
        }
        let _ = runner.idle().await.unwrap();
        for run in &started {
            let status = server.record(run).run.status;
            assert!(
                matches!(
                    status,
                    Status::Completed {
                        output: _,
                        ended_at: _
                    }
                ),
                "{run:?}: {status:?}"
            );
        }
    });
}

/// The task gives the thread back to the runtime after each thing that it does, so that another task of the runtime goes on between any two of its writes.
///
/// Scenario: a task of the runtime counts each of its polls, and asks at each to be polled again at once, so that it goes on whenever the runner's task gives the thread back; over a wrapper that notes the count with each write kept, two runs of the two waits are started and the clock is moved a minute on, then a second more, so that the task fires four timers at once and makes the steps that take them, then fires the four that those steps set and makes the steps that end the runs; then two runs of the thin workflow with an order of more than 100 cents are stepped to their open attempts, and a worker takes two jobs in one `take`.
///
/// Expected behavior:
/// - the `take` is handed both attempts, and the count rises between every two writes that the tables keep, of the 22 that they keep, the two hand-outs among them.
#[test]
fn the_task_gives_the_thread_back_after_each_thing_that_it_does() {
    let counter = Arc::new(AtomicU64::new(0));
    let server = Server::over(Store::counting(Arc::clone(&counter)));
    on_one_thread(async {
        let counting = Arc::clone(&counter);
        let _counting = tokio::spawn(poll_fn(move |context| {
            counting.fetch_add(1, Ordering::SeqCst);
            context.waker().wake_by_ref();
            Poll::<()>::Pending
        }));
        let (runner, _task) = server.going();
        let two_waits = case("two_waits");
        for _ in 0..2 {
            let _ = server.start(&runner, &two_waits).await;
        }
        let _ = runner.idle().await.unwrap();
        server.move_to(server.now().later_by(Duration::from_secs(60)));
        let _ = runner.idle().await.unwrap();
        server.move_to(server.now().later_by(Duration::from_secs(1)));
        let _ = runner.idle().await.unwrap();
        let thin = case("thin_big");
        for _ in 0..2 {
            let _ = server.start(&runner, &thin).await;
        }
        let _ = runner.idle().await.unwrap();
        let taken = runner.take(&shop(), &take_of(None, 2)).await.unwrap();
        assert_eq!(taken.jobs.len(), 2);
    });
    let written = server.store.written();
    let handed_out = (written.iter()).filter(|written| written.method == Method::HandOut);
    assert_eq!(handed_out.count(), 2);
    let polled: Vec<u64> = written.iter().map(|written| written.polled).collect();
    assert_eq!(polled.len(), 22, "{polled:?}");
    assert!(polled.windows(2).all(|two| two[0] < two[1]), "{polled:?}");
}
