// SPDX-License-Identifier: Apache-2.0
//! J1 and J2 of local §8, each case written once and run over SQLite in memory here and, in `on_postgres`, over a store in Postgres: a server ended by force at each write of a run, before the write reaches the store and after the store kept it, and a server that starts again over the store, which goes on from the store alone (local §6). `after_a_hand_out` holds the one ending that takes an attempt from its run, after the store kept a hand-out and before it is answered, `at_random` a run whose servers are ended several times, at writes that are drawn, and `mounted` a run whose step settles an attempt that no runner mounts. A server ended between the read of the limits and the write of a failure that the engine makes records that failure once: the next server reads the limit again, and an attempt settled once is not settled again. A worker's call of a task that has ended is unavailable, and so is one that it was asked before it ended and did not answer.

mod after_a_hand_out;
mod at_random;
mod mounted;
mod on_postgres;

use std::mem::replace;
use std::num::NonZeroU64;
use std::pin::pin;

use futures_util::future::select;
use kinegraph_runner::{Case, Observed, Ran, Unavailable, cases, observed};
use kinegraph_runner_local::{LocalRunner, NotAnswered};
use runs::{Job, RunId, Settlement};
use serde_json::json;
use tokio::task::JoinHandle;

use crate::driver::{go_on, handed, ran_read, settle_of, take_of};
use crate::kept::Over;
use crate::limits::{after, beat, beat_of, made_read, make_live};
use crate::plants::{Ending, Method};
use crate::{Server, case, revision, shop};

/// Returns a server over the store that `over` gives, in whose space `shop` the workflow of `case` is live, whether the case is one of the runners' suite's or a test's own.
fn server_of(over: &Over<'_>, case: &Case) -> Server {
    let server = Server::over(over.store());
    server.deployments.deploy(&shop(), &[revision(case)]);
    server
}

/// Returns the methods of the writes that the store that `over` gives keeps of a run of `case` that no server's end stops, in their order.
pub(crate) fn writes_of(over: &Over<'_>, case: &Case) -> Vec<Method> {
    let server = server_of(over, case);
    over.run(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, case).await;
        go_on(&server, &runner, case, &run, &mut Vec::new())
            .await
            .unwrap();
    });
    (server.store.written().iter())
        .map(|written| written.method)
        .collect()
}

/// Drives the run `run` of `case` on `server`, through `runner`, whose task is `task`, until the server is ended by force at the write that the test named, or the run ends first, which the caller asks of the store; and then ends the task. The worker holds in `in_hand` what [`go_on`] says.
async fn go_on_until_ended(
    server: &Server,
    (runner, task): (&LocalRunner, &JoinHandle<()>),
    case: &Case,
    run: &RunId,
    in_hand: &mut Vec<Job>,
) {
    {
        let driven = pin!(go_on(server, runner, case, run, in_hand));
        let _ = select(driven, pin!(server.store.ended())).await;
    }
    task.abort();
}

/// Returns what was seen of a run of `case` whose servers, one after another over the store that `over` gives, are ended by force at `endings`, in that order, and which a last server drives to its end; with the number of each occurrence that a kept step took, in the order kept. An ending is the number of a write, counted from 1 over the writes that these servers make and the store keeps, whichever of them makes it, and whether the server is ended before the store keeps that write or after it kept it and before it is answered. Those writes are of that run alone: over SQLite its store is its own, and over Postgres no run before it in the schema is live, since a case starts none after one that failed. Panics where a server is not ended at its write.
pub(crate) fn ended_at(
    over: &Over<'_>,
    case: &Case,
    endings: &[(u32, Ending)],
) -> (Ran, Vec<NonZeroU64>) {
    let mut server = server_of(over, case);
    over.run(async {
        // Each server that was ended is held until the run has ended, and its connections to a database with it.
        let mut before = Vec::new();
        let mut in_hand = Vec::new();
        let (mut runner, mut task) = server.runner();
        let run = server.start(&runner, case).await;
        for (number, ending) in endings {
            let kept = u32::try_from(server.store.written().len()).unwrap();
            server.store.end_at(number - kept, *ending);
            let going = (&runner, &tokio::spawn(task.go_on()));
            go_on_until_ended(&server, going, case, &run, &mut in_hand).await;
            assert!(
                server.store.was_ended(),
                "no server was ended at write {number}"
            );
            let next = server.again();
            before.push(replace(&mut server, next));
            (runner, task) = server.runner();
        }
        let _task = tokio::spawn(task.go_on());
        go_on(&server, &runner, case, &run, &mut in_hand)
            .await
            .unwrap();
        (ran_read(&server, &run).await, taken_of(&server, &run))
    })
}

/// Returns the number of each occurrence of `run` that a kept step took, on `server` and on the servers before it over its store, in the order kept.
fn taken_of(server: &Server, run: &RunId) -> Vec<NonZeroU64> {
    (server.store.written().into_iter())
        .filter(|written| written.method == Method::Step && written.run == *run)
        .filter_map(|written| written.taken)
        .collect()
}

/// Returns the numbers 1, 2, 3 and on, as many as `count`.
pub(crate) fn up_to(count: usize) -> Vec<NonZeroU64> {
    let count = u64::try_from(count).unwrap();
    (1..=count).filter_map(NonZeroU64::new).collect()
}

/// A step is whole or not there, and every occurrence recorded is taken once, in its order, however the server is ended (J1, J2).
///
/// Scenario: of each of the runners' suite's five cases, a run is driven to its end once for each write that the store keeps of it and for each of the two endings: its first server ended by force at that write, before the store keeps it or after it kept it and before it is answered; and a second server over the same store, with the first's clock, drives it on, its worker settling first each job whose settlement was not answered. One ending is left out: a server ended after the store kept a hand-out, before it is answered. No worker then holds the attempt, which the engine settles as failed at its first limit and not as the case says; `a_server_ended_after_a_kept_hand_out_loses_that_attempt_once_and_nothing_else` holds that ending.
///
/// Expected behavior:
/// - each run gives the observations and the commands, in their order, that the case says, each command once;
/// - the steps that the store keeps take the run's occurrences 1, 2, 3 and on, each once and in that order;
/// - seventy runs were started: one of each case, for the writes that the store keeps of it, one for each of the seven hand-outs, and two for each of the twenty-nine other writes.
#[test]
fn a_server_ended_at_any_write_loses_nothing_and_takes_nothing_twice() {
    assert_eq!(ended_at_each_write(&Over::Sqlite), 70);
}

/// Holds J1 and J2 of each of the runners' suite's cases, whose servers' stores `over` gives, and returns how many runs it started.
fn ended_at_each_write(over: &Over<'_>) -> i64 {
    let mut started = 0;
    for case in cases() {
        let name = case.name;
        let writes = writes_of(over, &case);
        started += 1;
        for (at, method) in (1..).zip(&writes) {
            for ending in [Ending::Before, Ending::After] {
                if *method == Method::HandOut && ending == Ending::After {
                    continue;
                }
                let (ran, taken) = ended_at(over, &case, &[(at, ending)]);
                started += 1;
                let seen = observed(&ran);
                let expected: &Observed = &case.expected;
                let at_write = format!("{name}, write {at} ({method:?}), {ending:?}");
                assert_eq!(seen.run, expected.run, "{at_write}");
                assert_eq!(seen.firings, expected.firings, "{at_write}");
                assert_eq!(seen.tokens, expected.tokens, "{at_write}");
                assert_eq!(seen.commands, expected.commands, "{at_write}");
                assert_eq!(taken, up_to(taken.len()), "{at_write}");
            }
        }
    }
    started
}

/// A server ended at the write of a failure that the engine makes, before the store keeps it or after, records that failure once: the next server reads the limit again where it was not kept, and does not settle again an attempt that was.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is started, and no worker takes; its first server is ended by force at the write of `attempt.no_worker` 60 seconds on, before the store keeps it and, apart, after; a second server starts over the store with the first's clock.
///
/// Expected behavior:
/// - of each ending, the run's occurrences hold `attempt.no_worker` once, recorded 60 seconds on.
#[test]
fn a_server_ended_at_the_write_of_a_failure_that_the_engine_makes_records_it_once() {
    for ending in [Ending::Before, Ending::After] {
        ended_at_a_failure(&Over::Sqlite, ending);
    }
}

/// Holds that the failure at whose write a server is ended, where `ending` says, is recorded once, over the store that `over` gives.
fn ended_at_a_failure(over: &Over<'_>, ending: Ending) {
    let first = Server::over(over.store());
    let at = first.now();
    over.run(async {
        let (runner, task) = first.going();
        let run = first.start(&runner, &case("thin_big")).await;
        let _ = runner.idle().await.unwrap();
        let writes = u32::try_from(first.store.written().len()).unwrap();
        first.store.end_at(writes + 1, ending);
        first.move_to(after(at, 60));
        first.store.ended().await;
        task.abort();
        let second = first.again();
        let (runner, _task) = second.going();
        let _ = runner.idle().await.unwrap();
        let failed = vec![("attempt.no_worker".to_owned(), after(at, 60))];
        assert_eq!(made_read(&second, &run).await, failed, "{ending:?}");
    });
}

/// A server that starts settles as failed each attempt whose limit came while no server ran, each with the failure of the limit that it passed first, recorded with the clock of the server that starts (local §6).
///
/// Scenario: on a first server, the thin workflow's refund taking 120 seconds, three runs with an order of more than 100 cents are started: the first's attempt handed out at once, the second's handed out at once and beaten 60 seconds on, and the third started then and never handed out. The first server is gone, and a second starts over the store an hour on.
///
/// Expected behavior:
/// - the first run's occurrences hold `attempt.lost`, the second's `attempt.timed_out`, and the third's `attempt.no_worker`, each recorded an hour on.
#[test]
fn a_server_that_starts_settles_each_attempt_whose_limit_came_while_none_ran() {
    limits_that_came_while_none_ran(&Over::Sqlite);
}

/// Holds that a server that starts settles each attempt whose limit came while none ran, over the store that `over` gives.
fn limits_that_came_while_none_ran(over: &Over<'_>) {
    let first = Server::over(over.store());
    make_live(&first, 120);
    let at = first.now();
    let runs = over.run(async {
        let (runner, _task) = first.going();
        let lost = first.start(&runner, &case("thin_big")).await;
        let _ = handed(&runner).await;
        let timed_out = first.start(&runner, &case("thin_big")).await;
        let _ = runner.idle().await.unwrap();
        let beaten = runner.take(&shop(), &take_of(None, 1)).await.unwrap().jobs;
        first.move_to(after(at, 60));
        let job = &beaten[0];
        assert_eq!(crate::jobs::run_of(job), &timed_out);
        assert!(beat(&runner, &job.key, job.attempt).await.is_ok());
        let no_worker = first.start(&runner, &case("thin_big")).await;
        let _ = runner.idle().await.unwrap();
        [lost, timed_out, no_worker]
    });
    first.move_to(after(at, 3_600));
    let second = first.again();
    let failed = over.run(async {
        let (runner, _task) = second.going();
        let _ = runner.idle().await.unwrap();
        let mut failed: Vec<Vec<(String, _)>> = Vec::new();
        for run in &runs {
            failed.push(made_read(&second, run).await);
        }
        failed
    });
    let hour = after(at, 3_600);
    let expected: Vec<Vec<(String, _)>> =
        ["attempt.lost", "attempt.timed_out", "attempt.no_worker"]
            .into_iter()
            .map(|error_type| vec![(error_type.to_owned(), hour)])
            .collect();
    assert_eq!(failed, expected);
}

/// A worker's `take`, `beat` and `settle` of a server whose task has ended are each answered unavailable, and so are a `beat` and a `settle` asked before it ended that it did not answer: no task answers them, and a server that starts may.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is started and its attempt handed out; the worker beats the attempt and settles it with the refund's result, and before the task answers either, it is ended by force; then the worker takes, beats the attempt and settles it again.
///
/// Expected behavior:
/// - the beat and the settle asked before the task ended are each answered unavailable;
/// - the take, the beat and the settle asked after it ended are each answered unavailable.
#[test]
fn a_worker_s_calls_of_a_task_that_has_ended_are_unavailable() {
    calls_of_a_task_that_has_ended(&Over::Sqlite);
}

/// Holds that a worker's calls of a task that has ended are unavailable, over the store that `over` gives.
fn calls_of_a_task_that_has_ended(over: &Over<'_>) {
    let server = Server::over(over.store());
    over.run(async {
        let (runner, task) = server.going();
        let _ = server.start(&runner, &case("thin_big")).await;
        let job = handed(&runner).await.remove(0);
        let result = Settlement::Result(json!({"refund_id": "r-1"}));
        let beat_asked = runner.beat(&shop(), &beat_of(&job.key, job.attempt));
        let body = settle_of(&job.key, job.attempt, result);
        let settle_asked = runner.settle(&shop(), &body);
        task.abort();
        let _ = task.await;
        assert_eq!(beat_asked.await, Err(NotAnswered::Unavailable));
        assert_eq!(settle_asked.await, Err(NotAnswered::Unavailable));
        let reply = runner.take(&shop(), &take_of(None, 1)).await;
        assert_eq!(reply, Err(Unavailable));
        let beaten = beat(&runner, &job.key, job.attempt).await;
        assert_eq!(beaten, Err(NotAnswered::Unavailable));
        let answer = runner.settle(&shop(), &body).await;
        assert_eq!(answer, Err(NotAnswered::Unavailable));
    });
}
