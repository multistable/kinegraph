// SPDX-License-Identifier: Apache-2.0
//! What a worker's `settle` is answered (local §4, worker §3): `accepted` once the settlement is recorded; `violated`, with its violation, once a settlement that does not pass is recorded as the failure that the engine makes of it; `unknown` where the store holds no such attempt of the space, or the attempt was never handed out; `ended` where the attempt has ended, whatever was settled; and unavailable where the store did not serve the call.

use graphs::ErrorType;
use kept_live_runs::{NotRead, NotSettled};
use kinegraph_runner::Unavailable;
use runs::{Command, Error, Failure, Found, JobKey, Pointer, Settle, SettleReply, Settlement};
use serde_json::{Map, Value, json};

use crate::driver::handed;
use crate::limits::{asked, made, settle_of as settled_with};
use crate::plants::{Method, Plant};
use crate::{Server, case, on_one_thread, shop};

/// Returns a `settle` of the attempt `attempt` of the job `job`, with the refund's result.
fn settle_of(job: &JobKey, attempt: u32) -> Settle {
    Settle {
        key: job.clone(),
        attempt: attempt.try_into().unwrap(),
        settlement: Settlement::Result(json!({"refund_id": "r-1"})),
    }
}

/// A `settle` is answered `accepted` once recorded, `unknown` of an attempt that the store does not hold or that was never handed out, and `ended` of an attempt that has ended.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is stepped to its open attempt; a worker settles it before it is handed out, a job that no run has, and an attempt of its job that was never made; then the attempt is handed out and settled twice.
///
/// Expected behavior:
/// - before the hand-out, `unknown`; of the other job and of the attempt never made, `unknown`;
/// - after it, `accepted`, then `ended`, the run having completed.
#[test]
fn a_settle_is_answered_by_what_the_store_holds_of_its_attempt() {
    let server = Server::new();
    on_one_thread(async {
        let (runner, _task) = server.going();
        let _ = server.start(&runner, &case("thin_big")).await;
        let _ = runner.idle().await.unwrap();
        let job = server.store.written().into_iter().find_map(|written| {
            written
                .commands
                .into_iter()
                .find_map(|command| match command {
                    Command::Run(attempt) => Some(attempt.job),
                    Command::SetTimer { key: _, at: _ } | Command::Finish { key: _, ended: _ } => {
                        None
                    }
                })
        });
        let job = job.unwrap();
        let answer = |body: Settle| runner.settle(&shop(), &body);
        assert_eq!(answer(settle_of(&job, 1)).await, Ok(SettleReply::Unknown));
        let other = JobKey("[\"elsewhere\"]".to_owned());
        assert_eq!(answer(settle_of(&other, 1)).await, Ok(SettleReply::Unknown));
        assert_eq!(answer(settle_of(&job, 2)).await, Ok(SettleReply::Unknown));
        assert_eq!(handed(&runner).await.len(), 1);
        assert_eq!(answer(settle_of(&job, 1)).await, Ok(SettleReply::Accepted));
        let _ = runner.idle().await.unwrap();
        assert_eq!(answer(settle_of(&job, 1)).await, Ok(SettleReply::Ended));
    });
}

/// A `settle` whose read of the attempt, or whose record, the store does not serve is answered that the runner is unavailable, and the worker may settle again.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is stepped and its attempt handed out; the worker settles it while the store does not serve the read of the attempt, then while it does not serve the record of the settlement, and then once more.
///
/// Expected behavior:
/// - the first two are answered unavailable, and the third `accepted`.
#[test]
fn a_settle_that_the_store_does_not_serve_is_unavailable() {
    let server = Server::new();
    server
        .store
        .plant(Method::Attempt, 1, Plant::Unread(NotRead::Unavailable));
    server.store.plant(
        Method::RecordSettled,
        1,
        Plant::Settled(NotSettled::Unavailable),
    );
    on_one_thread(async {
        let (runner, _task) = server.going();
        let _ = server.start(&runner, &case("thin_big")).await;
        let jobs = handed(&runner).await;
        let body = settle_of(&jobs[0].key, 1);
        assert_eq!(runner.settle(&shop(), &body).await, Err(Unavailable));
        assert_eq!(runner.settle(&shop(), &body).await, Err(Unavailable));
        assert_eq!(
            runner.settle(&shop(), &body).await,
            Ok(SettleReply::Accepted)
        );
    });
}

/// Returns a failure of `error_type`, with `details` where they are given, that says another attempt could help.
fn failure(error_type: &str, details: Option<Map<String, Value>>) -> Settlement {
    Settlement::Failure(Failure {
        error: Error {
            error_type: ErrorType(error_type.to_owned()),
            message: "It failed.".to_owned(),
            details,
        },
        retryable: true,
        retry_after_seconds: None,
    })
}

/// A `settle` that does not pass is answered `violated`, with its violation, once it is recorded as the failure that the engine makes of it, after which the machine asks for the next attempt (worker §3, errors §4).
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is stepped and its attempt handed out; apart, the worker settles it with a result whose `refund_id` is a number; with a failure of `shop.lost`, which the kind does not state; and with a `shop.refused` whose details are left out.
///
/// Expected behavior:
/// - each is answered `violated`, at `/refund_id` where a number was found, at `/type` where a text was found, and at `/details` where nothing was found;
/// - the run's occurrences hold `result.violated`, `failure.violated` and `failure.violated` in turn, recorded at the settle's instant, and the run asks for its second attempt.
#[test]
fn a_settle_that_does_not_pass_is_violated_and_recorded_as_the_engine_s_failure() {
    let at = |key: &str| Pointer::root().key(key);
    let cases = [
        (
            Settlement::Result(json!({"refund_id": 5})),
            "result.violated",
            at("refund_id"),
            Found::Number,
        ),
        (
            failure("shop.lost", None),
            "failure.violated",
            at("type"),
            Found::String,
        ),
        (
            failure("shop.refused", None),
            "failure.violated",
            at("details"),
            Found::Missing,
        ),
    ];
    for (settlement, error_type, pointer, found) in cases {
        let server = Server::new();
        on_one_thread(async {
            let (runner, _task) = server.going();
            let run = server.start(&runner, &case("thin_big")).await;
            let job = handed(&runner).await.remove(0);
            let answer = runner
                .settle(&shop(), &settled_with(&job, settlement))
                .await;
            let Ok(SettleReply::Violated(violation)) = answer else {
                panic!("{error_type}: {answer:?}");
            };
            assert_eq!((violation.at, violation.found), (pointer, found));
            let _ = runner.idle().await.unwrap();
            let failed = vec![(error_type.to_owned(), server.now())];
            assert_eq!(made(&server, &run), failed);
            assert_eq!(asked(&server, &run), vec![1, 2], "{error_type}");
        });
    }
}

/// A `settle` that does not pass, of an attempt that has ended, is answered `ended` and not `violated`, and nothing of it is recorded: the end is read before anything is judged (worker §4).
///
/// Scenario: a run of the thin workflow whose refund fails twice is stepped and its attempt handed out; the worker settles it as `shop.busy`, which passes; then it settles it again with a result whose `refund_id` is a number.
///
/// Expected behavior:
/// - the first is answered `accepted`, and the second `ended`;
/// - the run's occurrences hold no failure that the engine made.
#[test]
fn a_violating_settlement_of_an_ended_attempt_is_ended() {
    let server = Server::new();
    on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &case("thin_retried")).await;
        let job = handed(&runner).await.remove(0);
        let busy = settled_with(&job, failure("shop.busy", None));
        assert_eq!(
            runner.settle(&shop(), &busy).await,
            Ok(SettleReply::Accepted)
        );
        let _ = runner.idle().await.unwrap();
        let violating = settled_with(&job, Settlement::Result(json!({"refund_id": 5})));
        assert_eq!(
            runner.settle(&shop(), &violating).await,
            Ok(SettleReply::Ended)
        );
        assert_eq!(made(&server, &run), Vec::new());
    });
}
