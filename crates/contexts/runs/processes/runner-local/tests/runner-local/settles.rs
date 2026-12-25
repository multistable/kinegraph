// SPDX-License-Identifier: Apache-2.0
//! What a worker's `settle` is answered (local §4, worker §3): `accepted` once the settlement is recorded; `violated`, with its violation, once a settlement that does not pass is recorded as the failure that the engine makes of it; `unknown` where the store holds no such attempt of the space, or the attempt was never handed out; `ended` where the attempt has ended, whatever was settled; unavailable where the store or the deployments did not serve the call; and unreadable where the store cannot read back what it holds of the attempt or of the run, or the run's revision is kept nowhere or cannot be read back.

use std::num::NonZeroU32;
use std::sync::Arc;

use graphs::ErrorType;
use kept_live_runs::{NotRead, NotSettled};
use kinegraph_runner_local::NotAnswered;
use log::Level;
use runs::{Error, Failure, Found, Job, JobKey, Pointer, RunId, Settle, SettleReply, Settlement};
use serde_json::{Map, Value, json};

use crate::driver::{asked, handed, hashed, settle_of};
use crate::keeping_deployments::{Fault, Keeping};
use crate::limits::made;
use crate::plants::{Method, Plant};
use crate::said::{listen, said_with};
use crate::{Server, case, on_one_thread, shop};

/// Returns the refund's result.
fn refunded() -> Settlement {
    Settlement::Result(json!({"refund_id": "r-1"}))
}

/// A `settle` is answered `accepted` once recorded, `unknown` of an attempt that the store does not hold or that was never handed out, whether what was settled passes or not, and `ended` of an attempt that has ended.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is stepped to its open attempt; a worker settles it before it is handed out, with the refund's result and with a result whose `refund_id` is a number, settles a job that no run has, and an attempt of its job that was never made; then the attempt is handed out and settled twice.
///
/// Expected behavior:
/// - before the hand-out, `unknown`, both times; of the other job and of the attempt never made, `unknown`;
/// - after it, `accepted`, then `ended`, the run having completed;
/// - the run's occurrences hold no failure that the engine made.
#[test]
fn a_settle_is_answered_by_what_the_store_holds_of_its_attempt() {
    let server = Server::new();
    on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &case("thin_big")).await;
        let _ = runner.idle().await.unwrap();
        let job = asked(&server, &run).remove(0).job;
        let answer = |body: Settle| runner.settle(&shop(), &body);
        let first = |job: &JobKey| settle_of(job, NonZeroU32::MIN, refunded());
        assert_eq!(answer(first(&job)).await, Ok(SettleReply::Unknown));
        let violating = Settle {
            settlement: Settlement::Result(json!({"refund_id": 5})),
            ..first(&job)
        };
        assert_eq!(answer(violating).await, Ok(SettleReply::Unknown));
        let other = JobKey("[\"elsewhere\"]".to_owned());
        assert_eq!(answer(first(&other)).await, Ok(SettleReply::Unknown));
        let never_made = settle_of(&job, NonZeroU32::new(2).unwrap(), refunded());
        assert_eq!(answer(never_made).await, Ok(SettleReply::Unknown));
        assert_eq!(handed(&runner).await.len(), 1);
        assert_eq!(answer(first(&job)).await, Ok(SettleReply::Accepted));
        let _ = runner.idle().await.unwrap();
        assert_eq!(answer(first(&job)).await, Ok(SettleReply::Ended));
        assert_eq!(made(&server, &run), Vec::new());
    });
}

/// A `settle` whose read of the attempt, or whose record, the store does not serve is answered unavailable, and the worker may settle again.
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
        let body = settle_of(&jobs[0].key, NonZeroU32::MIN, refunded());
        let unavailable = Err(NotAnswered::Unavailable);
        assert_eq!(runner.settle(&shop(), &body).await, unavailable);
        assert_eq!(runner.settle(&shop(), &body).await, unavailable);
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
            let body = settle_of(&job.key, job.attempt, settlement);
            let answer = runner.settle(&shop(), &body).await;
            let Ok(SettleReply::Violated(violation)) = answer else {
                panic!("{error_type}: {answer:?}");
            };
            assert_eq!((violation.at, violation.found), (pointer, found));
            let _ = runner.idle().await.unwrap();
            let failed = vec![(error_type.to_owned(), server.now())];
            assert_eq!(made(&server, &run), failed);
            let numbers: Vec<u32> = (asked(&server, &run).iter())
                .map(|attempt| attempt.attempt.get())
                .collect();
            assert_eq!(numbers, [1, 2], "{error_type}");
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
        let busy = settle_of(&job.key, job.attempt, failure("shop.busy", None));
        assert_eq!(
            runner.settle(&shop(), &busy).await,
            Ok(SettleReply::Accepted)
        );
        let _ = runner.idle().await.unwrap();
        let numbered = Settlement::Result(json!({"refund_id": 5}));
        let violating = settle_of(&job.key, job.attempt, numbered);
        assert_eq!(
            runner.settle(&shop(), &violating).await,
            Ok(SettleReply::Ended)
        );
        assert_eq!(made(&server, &run), Vec::new());
    });
}

/// Returns the server that starts over `first`'s store with `deployments`, its clock where `first`'s stands, whose store does not serve the list of live runs as it starts, so that the worker's `settle` is the first of its calls to read the run's revision's graph.
fn unlisted(first: &Server, deployments: Keeping) -> Server {
    let server = Server {
        deployments: Arc::new(deployments),
        ..first.again()
    };
    let unread = Plant::Unread(NotRead::Unavailable);
    server.store.plant(Method::Live, 1, unread);
    server
}

/// Returns the run that `first` starts of the thin workflow with an order of more than 100 cents, and the job of its attempt, handed out.
fn held(first: &Server) -> (RunId, Job) {
    on_one_thread(async {
        let (runner, _task) = first.going();
        let run = first.start(&runner, &case("thin_big")).await;
        (run, handed(&runner).await.remove(0))
    })
}

/// A `settle` whose run's revision's graph the deployments do not serve is answered unavailable, records nothing and says nothing at `error`, and a server that is served them answers the same `settle` `accepted`.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is started and its attempt handed out; a second server starts over the store, which does not serve its list of live runs, and is not served the deployments; the worker settles the attempt with the refund's result there; then a third server starts over the store, served them, and the worker settles it again.
///
/// Expected behavior:
/// - the second server answers unavailable, keeps no write and says no line of the run at `error`;
/// - the third answers `accepted`.
#[test]
fn a_settle_whose_graph_is_not_served_is_unavailable() {
    listen();
    let first = Server::new();
    let (run, job) = held(&first);
    let kept = first.store.written().len();
    let second = unlisted(&first, Keeping::with(Fault::Unavailable));
    let body = settle_of(&job.key, job.attempt, refunded());
    let answer = on_one_thread(async {
        let (runner, _task) = second.going();
        runner.settle(&shop(), &body).await
    });
    assert_eq!(answer, Err(NotAnswered::Unavailable));
    assert_eq!(first.store.written().len(), kept);
    let errors = (said_with(&run.0).into_iter()).filter(|(level, _)| *level == Level::Error);
    assert_eq!(errors.count(), 0);
    let third = first.again();
    let answer = on_one_thread(async {
        let (runner, _task) = third.going();
        runner.settle(&shop(), &body).await
    });
    assert_eq!(answer, Ok(SettleReply::Accepted));
}

/// Settles, on a second server over the store of a first, which does not serve its list of live runs and is handed `deployments`, the attempt of a run of the thin workflow that the first started and handed out, with the refund's result; and holds that the second server answers unreadable, keeps no write, and says one line of the run at `error`, that it is set aside, ending with `why`.
fn set_aside_at_its_settle(deployments: Keeping, why: &str) {
    listen();
    let first = Server::new();
    let (run, job) = held(&first);
    let kept = first.store.written().len();
    let second = unlisted(&first, deployments);
    let answer = on_one_thread(async {
        let (runner, _task) = second.going();
        let body = settle_of(&job.key, job.attempt, refunded());
        runner.settle(&shop(), &body).await
    });
    assert_eq!(answer, Err(NotAnswered::Unreadable));
    assert_eq!(first.store.written().len(), kept);
    let said: Vec<String> = (said_with(&run.0).into_iter())
        .filter(|(level, _)| *level == Level::Error)
        .map(|(_, line)| line)
        .collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("is set aside until a server starts"),
        "{}",
        said[0]
    );
    assert!(said[0].ends_with(why), "{}", said[0]);
}

/// A `settle` whose run's revision is kept nowhere is answered unreadable, records nothing, and sets the run aside, said once at `error` (local §7).
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is started and its attempt handed out; a second server starts over the store, which does not serve its list of live runs, with no revision kept; the worker settles the attempt with the refund's result there.
///
/// Expected behavior:
/// - the second server answers unreadable and keeps no write;
/// - it says one line of the run at `error`, that it is set aside as no revision is kept under its revision's digest.
#[test]
fn a_settle_whose_revision_is_not_kept_sets_its_run_aside() {
    let why = "no revision is kept under its revision's digest";
    set_aside_at_its_settle(Keeping::default(), why);
}

/// A `settle` whose run's revision what keeps the deployments cannot read back is answered unreadable, records nothing, and sets the run aside, said once at `error` (local §7).
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is started and its attempt handed out; a second server starts over the store, which does not serve its list of live runs, and what keeps its deployments cannot read back what it holds; the worker settles the attempt with the refund's result there.
///
/// Expected behavior:
/// - the second server answers unreadable and keeps no write;
/// - it says one line of the run at `error`, that it is set aside as its revision cannot be read back.
#[test]
fn a_settle_whose_revision_cannot_be_read_back_is_unreadable_and_sets_its_run_aside() {
    let why = "its revision cannot be read back, or its texts are not the revision that they were kept as";
    set_aside_at_its_settle(Keeping::with(Fault::Unreadable), why);
}

/// A `settle` whose attempt the store cannot read back is answered unreadable, said at `error` as a beat's is, and so is one whose run's record it cannot read back as the `settle` reads it, which sets the run aside: what the store holds is a fault of the server's own (local §7).
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is stepped and its attempt handed out; the worker settles it twice while the store cannot read back what it holds of the attempt, and then once more. Then such a run is started and its attempt handed out, and a second server starts over the store, which does not serve its list of live runs; the worker settles the attempt there while the store cannot read back the run's record, and then once more.
///
/// Expected behavior:
/// - of the first run, the first two `settle`s are answered unreadable, and the third `accepted`;
/// - two lines are said at `error` that hold the SHA-256 of the first attempt's key, each of which names the space `shop` and that the store cannot read back what it holds of the attempt;
/// - no line holds the attempt's key as it is;
/// - of the second, both are answered unreadable, the second as the run is set aside, and the second server keeps no write.
#[test]
fn a_settle_whose_attempt_or_record_the_store_cannot_read_back_is_unreadable() {
    listen();
    let server = Server::new();
    for number in [1, 2] {
        let unreadable = Plant::Unread(NotRead::Unreadable);
        server.store.plant(Method::Attempt, number, unreadable);
    }
    let job = on_one_thread(async {
        let (runner, _task) = server.going();
        let _ = server.start(&runner, &case("thin_big")).await;
        let job = handed(&runner).await.remove(0);
        let body = settle_of(&job.key, NonZeroU32::MIN, refunded());
        for _ in 0..2 {
            let answer = runner.settle(&shop(), &body).await;
            assert_eq!(answer, Err(NotAnswered::Unreadable));
        }
        let answer = runner.settle(&shop(), &body).await;
        assert_eq!(answer, Ok(SettleReply::Accepted));
        job
    });
    let said: Vec<String> = (said_with(&hashed(&job.key, NonZeroU32::MIN)).into_iter())
        .filter(|(level, _)| *level == Level::Error)
        .map(|(_, line)| line)
        .collect();
    assert_eq!(said.len(), 2, "{said:?}");
    for line in &said {
        assert!(line.contains("of the space shop"), "{line}");
        let case = "the store cannot read back what it holds of the attempt";
        assert!(line.ends_with(case), "{line}");
    }
    let key = machine::attempt_key(&job.key, NonZeroU32::MIN);
    assert_eq!(said_with(&key.0), Vec::new());

    let first = Server::new();
    let (_, job) = held(&first);
    let kept = first.store.written().len();
    let second = unlisted(&first, Keeping::default());
    let next = second.store.calls(Method::Parts) + 1;
    let plant = Plant::PartsUnread(kept_runs::NotRead::Unreadable);
    second.store.plant(Method::Parts, next, plant);
    let answers = on_one_thread(async {
        let (runner, _task) = second.going();
        let body = settle_of(&job.key, job.attempt, refunded());
        let once = runner.settle(&shop(), &body).await;
        (once, runner.settle(&shop(), &body).await)
    });
    let unreadable = || Err(NotAnswered::Unreadable);
    assert_eq!(answers, (unreadable(), unreadable()));
    assert_eq!(first.store.written().len(), kept);
}
