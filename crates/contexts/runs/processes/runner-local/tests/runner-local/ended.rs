// SPDX-License-Identifier: Apache-2.0
//! J1 and J2 of local §8, each case written once and run over SQLite in memory here and, in `on_postgres`, over a store in Postgres: a server ended by force at each write of a run, before the write reaches the store and after the store kept it, and a server that starts again over the store, which goes on from the store alone (local §6). A server ended between the read of the limits and the write of a failure that the engine makes records that failure once: the next server reads the limit again, and an attempt settled once is not settled again. A worker's call of a task that has ended is unavailable, and so is one that it was asked before it ended and did not answer.

mod on_postgres;

use std::num::NonZeroU64;
use std::pin::pin;

use futures_util::future::select;
use kinegraph_runner::{Case, Observed, Ran, Unavailable, cases, observed};
use kinegraph_runner_local::NotAnswered;
use runs::Settlement;
use serde_json::json;

use crate::driver::{go_on, handed, ran_read, settle_of, take_of};
use crate::kept::Over;
use crate::limits::{after, beat, beat_of, made_read, make_live};
use crate::plants::{Ending, Method};
use crate::{Server, case, shop};

/// Returns the methods of the writes that the store that `over` gives keeps of a run of `case` that no server's end stops, in their order.
fn writes_of(over: &Over<'_>, case: &Case) -> Vec<Method> {
    let server = Server::over(over.store());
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

/// Returns what was seen of a run of `case` whose first server, over the store that `over` gives, is ended by force at write `number`, where `ending` says, and which a second server over the same store drives to its end; with the number of each occurrence that a kept step took, in the order kept.
fn ended_at(over: &Over<'_>, case: &Case, number: u32, ending: Ending) -> (Ran, Vec<NonZeroU64>) {
    let first = Server::over(over.store());
    first.store.end_at(number, ending);
    over.run(async {
        let (runner, task) = first.going();
        let run = first.start(&runner, case).await;
        let mut in_hand = Vec::new();
        {
            let driven = pin!(go_on(&first, &runner, case, &run, &mut in_hand));
            let _ = select(driven, pin!(first.store.ended())).await;
        }
        assert!(
            first.store.was_ended(),
            "the first server was not ended at write {number}"
        );
        task.abort();
        let second = first.again();
        let (runner, _task) = second.going();
        go_on(&second, &runner, case, &run, &mut in_hand)
            .await
            .unwrap();
        let ran = ran_read(&second, &run).await;
        let taken = (second.store.written().into_iter())
            .filter(|written| written.method == Method::Step && written.run == run)
            .filter_map(|written| written.taken)
            .collect();
        (ran, taken)
    })
}

/// A step is whole or not there, and every occurrence recorded is taken once, in its order, however the server is ended (J1, J2).
///
/// Scenario: of each of the runners' suite's five cases, a run is driven to its end once for each write that the store keeps of it and for each of the two endings: its first server ended by force at that write, before the store keeps it or after it kept it and before it is answered; and a second server over the same store, with the first's clock, drives it on, its worker settling first each job whose settlement was not answered. One ending is left out: a server ended after the store kept a hand-out, before it is answered. No worker then holds the attempt, which the engine settles as failed at its deadline, so the run asks for an attempt that the case does not.
///
/// Expected behavior:
/// - each run gives the observations and the commands, in their order, that the case says, each command once;
/// - the steps that the store keeps take the run's occurrences 1, 2, 3 and on, each once and in that order.
#[test]
fn a_server_ended_at_any_write_loses_nothing_and_takes_nothing_twice() {
    let _ = ended_at_each_write(&Over::Sqlite);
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
                let (ran, taken) = ended_at(over, &case, at, ending);
                started += 1;
                let seen = observed(&ran);
                let expected: &Observed = &case.expected;
                let at_write = format!("{name}, write {at} ({method:?}), {ending:?}");
                assert_eq!(seen.run, expected.run, "{at_write}");
                assert_eq!(seen.firings, expected.firings, "{at_write}");
                assert_eq!(seen.tokens, expected.tokens, "{at_write}");
                assert_eq!(seen.commands, expected.commands, "{at_write}");
                let count = u64::try_from(taken.len()).unwrap();
                let numbers: Vec<NonZeroU64> = (1..=count).filter_map(NonZeroU64::new).collect();
                assert_eq!(taken, numbers, "{at_write}");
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
