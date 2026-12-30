// SPDX-License-Identifier: Apache-2.0
//! The limits of the attempts that workers are handed (worker §4, local §4): before it answers a `take`, a `settle` or a `beat` of an instant, the task settles as failed, with `attempt.lost`, `attempt.timed_out` or `attempt.no_worker`, each attempt whose first limit came at or before it, so a `settle` and a `take` at that instant find the attempt ended, and where a failure that it makes of one is not recorded, each of the three has it recorded again first, and is unavailable where it is not; and the task wakes of itself at each limit, and not before.

use std::num::NonZeroU32;
use std::time::Duration;

use at_once::at_once;
use kept_live_runs::{KeptLiveRuns, NotSettled};
use kinegraph_runner::Unavailable;
use kinegraph_runner_local::{LocalRunner, NotAnswered};
use log::Level;
use runs::{Beat, BeatReply, BeatVerdict, Instant, Job, JobKey, Occurrence, RunId};
use runs::{SettleReply, Settled, Settlement};
use serde_json::{Value, json};

use crate::driver::{asked, handed, settle_of, take, take_of};
use crate::plants::{Method, Plant};
use crate::said::{listen, said_with};
use crate::{Server, case, on_one_thread, shop, workflow_of};

/// Returns a server over empty tables, in whose space `shop` the thin workflow is live with `timeout` seconds for an attempt at its refund.
pub(crate) fn timed(timeout: u32) -> Server {
    let server = Server::new();
    make_live(&server, timeout);
    server
}

/// Makes the thin workflow live in the space `shop` of `server` with `timeout` seconds for an attempt at its refund, in place of the revision that is live there; a run that is started keeps its own.
pub(crate) fn make_live(server: &Server, timeout: u32) {
    let thin = case("thin_big");
    let mut document: Value = serde_json::from_str(thin.document).unwrap();
    for node in document["nodes"].as_array_mut().unwrap() {
        if node["id"] == "refund" {
            node["timeout_seconds"] = json!(timeout);
        }
    }
    let text = document.to_string();
    let kept = crate::kept_texts::kept(&workflow_of(&thin), &text, thin.manifests);
    server.deployments.deploy(&shop(), &[kept]);
}

/// Returns the instant `seconds` after `at`.
pub(crate) fn after(at: Instant, seconds: u64) -> Instant {
    at.later_by(Duration::from_secs(seconds))
}

/// Returns what [`made_read`] does, of a server whose store answers at once.
pub(crate) fn made(server: &Server, run: &RunId) -> Vec<(String, Instant)> {
    at_once(made_read(server, run)).unwrap()
}

/// Returns each failure that the engine made of an attempt of `run` on `server`, as the tables hold the run's occurrences: its error type and the instant at which it was recorded, in the order recorded.
pub(crate) async fn made_read(server: &Server, run: &RunId) -> Vec<(String, Instant)> {
    let occurrences = server.store.tables().occurrences(&shop(), run).await;
    (occurrences.unwrap().recorded.into_iter())
        .filter_map(|recorded| {
            let Occurrence::AttemptSettled {
                key: _,
                settlement: Settled::Made(made),
            } = recorded.occurrence
            else {
                return None;
            };
            Some((made.failure().error.error_type.0.clone(), recorded.at))
        })
        .collect()
}

/// Returns how many lines at `warn` the server said since `listen` that name `run` and its space, `shop`.
pub(crate) fn warned(run: &RunId) -> usize {
    let named = format!("the run {} of the space shop", run.0);
    (said_with(&named).into_iter())
        .filter(|(level, _)| *level == Level::Warn)
        .count()
}

/// Returns the body of a worker's `beat` of the attempt `attempt` of the job `key`.
pub(crate) fn beat_of(key: &JobKey, attempt: NonZeroU32) -> Beat {
    serde_json::from_value(json!({
        "protocol": 1,
        "key": key,
        "attempt": attempt,
    }))
    .unwrap()
}

/// Returns what `runner` answers a `beat` in `shop` of the attempt `attempt` of the job `key`: its verdict, or why it gives none.
pub(crate) async fn beat(
    runner: &LocalRunner,
    key: &JobKey,
    attempt: NonZeroU32,
) -> Result<BeatVerdict, NotAnswered> {
    let reply = runner.beat(&shop(), &beat_of(key, attempt)).await;
    reply.map(|BeatReply { verdict }| verdict)
}

/// A `settle` at the instant of its attempt's limit is answered `ended`, whether what was settled passes or not, and the failure that the engine made at that limit is the one recorded.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is started and its attempt handed out at once; apart, its refund taking 300 seconds, it is settled with the refund's result 90 seconds on, and with a result that does not pass the schema of `main` 90 seconds on; and its refund taking 60 seconds, it is settled with the refund's result 60 seconds on.
///
/// Expected behavior:
/// - each is answered `ended`;
/// - the run's occurrences hold, of the first two, `attempt.lost` recorded 90 seconds on, and none of `result.violated`; of the third, `attempt.timed_out` recorded 60 seconds on.
#[test]
fn a_settlement_at_the_instant_of_its_attempt_s_limit_is_ended_and_the_engine_s_failure_is_recorded()
 {
    let passes = || Settlement::Result(json!({"refund_id": "r-1"}));
    let cases = [
        (300, passes(), 90, "attempt.lost"),
        (
            300,
            Settlement::Result(json!({"refund_id": 5})),
            90,
            "attempt.lost",
        ),
        (60, passes(), 60, "attempt.timed_out"),
    ];
    for (timeout, settlement, seconds, error_type) in cases {
        let server = timed(timeout);
        let at = server.now();
        on_one_thread(async {
            let (runner, _task) = server.going();
            let run = server.start(&runner, &case("thin_big")).await;
            let jobs = handed(&runner).await;
            server.move_to(after(at, seconds));
            let body = settle_of(&jobs[0].key, jobs[0].attempt, settlement);
            let answer = runner.settle(&shop(), &body).await;
            assert_eq!(answer, Ok(SettleReply::Ended), "{error_type}");
            let failed = vec![(error_type.to_owned(), after(at, seconds))];
            assert_eq!(made(&server, &run), failed);
        });
    }
}

/// While the failure that the engine makes of an attempt at its limit is not recorded, a `beat`, a `settle` and a `take` each have it recorded again first, and are answered unavailable where it is not that time too, with nothing of the worker's recorded; once it is recorded, the next call is served, and where no worker calls, the task records it a minute after it was last not recorded.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents, its refund taking 300 seconds, is started and its attempt handed out at once; 90 seconds on, as its 90 seconds with no beat come, the worker beats it, settles it with the refund's result and takes, while the store does not serve the record of the failure that the engine makes of it, as the limit comes and at each of the three calls; then the store serves, and the worker beats again, once at that instant and, apart, only a minute on, after the task has woken of itself.
///
/// Expected behavior:
/// - the beat, the settle and the take are each answered unavailable, each after the failure's record is asked of the store again, and the tables keep no settlement of the run;
/// - one line is said at `warn` that names the run and its space, as the limit comes, and none at the three calls;
/// - the task next wakes a minute on;
/// - the beat that follows is answered `stop`, and `attempt.lost` is recorded, with the instant of that beat 90 seconds on, and with the task's own a minute on, before the worker beats.
#[test]
fn a_worker_s_calls_are_unavailable_while_the_failure_of_a_limit_is_not_recorded() {
    listen();
    for seconds in [90, 150] {
        let server = timed(300);
        let at = server.now();
        for number in 1..=4 {
            let refused = Plant::Settled(NotSettled::Unavailable);
            server.store.plant(Method::RecordSettled, number, refused);
        }
        on_one_thread(async {
            let (runner, _task) = server.going();
            let run = server.start(&runner, &case("thin_big")).await;
            let job = handed(&runner).await.remove(0);
            server.move_to(after(at, 90));
            refused_for_the_limits(&runner, &job).await;
            assert_eq!(server.store.calls(Method::RecordSettled), 4);
            assert_eq!(warned(&run), 1);
            assert_eq!(made(&server, &run), Vec::new());
            assert_eq!(runner.idle().await.unwrap(), Some(after(at, 150)));
            let lost = vec![("attempt.lost".to_owned(), after(at, seconds))];
            if seconds == 150 {
                server.move_to(after(at, seconds));
                let _ = runner.idle().await.unwrap();
                assert_eq!(made(&server, &run), lost, "before a call");
            }
            let answer = beat(&runner, &job.key, job.attempt).await;
            assert_eq!(answer, Ok(BeatVerdict::Stop), "{seconds}");
            assert_eq!(made(&server, &run), lost);
        });
    }
}

/// Has a worker beat `job` through `runner`, settle it with the refund's result and take, and asks that each is answered unavailable.
pub(crate) async fn refused_for_the_limits(runner: &LocalRunner, job: &Job) {
    let beaten = beat(runner, &job.key, job.attempt).await;
    assert_eq!(beaten, Err(NotAnswered::Unavailable));
    let result = Settlement::Result(json!({"refund_id": "r-1"}));
    let body = settle_of(&job.key, job.attempt, result);
    let answer = runner.settle(&shop(), &body).await;
    assert_eq!(answer, Err(NotAnswered::Unavailable));
    let reply = runner.take(&shop(), &take(None)).await;
    assert_eq!(reply, Err(Unavailable));
}

/// A `take` at the instant at which an attempt's wait comes is handed nothing of it: the engine has settled it as failed, with `attempt.no_worker`.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is started, its refund taking 60 seconds; no worker takes until 60 seconds on, and then one takes with no wait.
///
/// Expected behavior:
/// - it is handed nothing;
/// - the run's occurrences hold `attempt.no_worker`, recorded 60 seconds on.
#[test]
fn a_take_at_the_instant_of_an_attempt_s_wait_is_handed_nothing_of_it() {
    let server = Server::new();
    let at = server.now();
    on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &case("thin_big")).await;
        let _ = runner.idle().await.unwrap();
        server.move_to(after(at, 60));
        let reply = runner.take(&shop(), &take(None)).await.unwrap();
        assert_eq!(reply.jobs, Vec::new());
        let failed = vec![("attempt.no_worker".to_owned(), after(at, 60))];
        assert_eq!(made(&server, &run), failed);
    });
}

/// The task wakes of itself at each limit of an attempt, and not before: it says so when idle, records the engine's failure at that instant with nothing asked of it, and the machine then asks for the next attempt.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is started. Apart: its refund taking 300 seconds, its attempt handed out at once; the same, beaten 80 seconds on; its refund taking 60 seconds, its attempt handed out at once; and its refund taking 60 seconds, its attempt never handed out. In each, the clock is moved to a second before the limit, and then to the limit.
///
/// Expected behavior:
/// - handed out and not beaten, the task says that it wakes 90 seconds on, and `attempt.lost` is recorded then; beaten, it says 90 seconds on, then 170, and `attempt.lost` is recorded 170 seconds on;
/// - with a refund of 60 seconds, `attempt.timed_out` 60 seconds on; never handed out, `attempt.no_worker` 60 seconds on;
/// - a second before, nothing is recorded; once each is recorded, the run asks for its second attempt.
#[test]
fn the_task_wakes_of_itself_at_each_limit_and_not_before() {
    let cases = [
        (300, true, None, 90, "attempt.lost"),
        (300, true, Some(80), 170, "attempt.lost"),
        (60, true, None, 60, "attempt.timed_out"),
        (60, false, None, 60, "attempt.no_worker"),
    ];
    for (timeout, handed_out, beaten, seconds, error_type) in cases {
        let server = timed(timeout);
        let at = server.now();
        on_one_thread(async {
            let (runner, _task) = server.going();
            let run = server.start(&runner, &case("thin_big")).await;
            let jobs = if handed_out {
                handed(&runner).await
            } else {
                Vec::new()
            };
            if let Some(beaten) = beaten {
                server.move_to(after(at, beaten));
                assert_eq!(
                    beat(&runner, &jobs[0].key, jobs[0].attempt).await,
                    Ok(BeatVerdict::GoOn)
                );
                assert_eq!(runner.idle().await, Ok(Some(after(at, 90))));
                server.move_to(after(at, 90));
            }
            let limit = after(at, seconds);
            assert_eq!(runner.idle().await, Ok(Some(limit)), "{error_type}");
            server.move_to(after(at, seconds - 1));
            assert_eq!(runner.idle().await, Ok(Some(limit)), "{error_type}");
            assert_eq!(made(&server, &run), Vec::new(), "{error_type}");
            server.move_to(limit);
            let _ = runner.idle().await.unwrap();
            assert_eq!(made(&server, &run), vec![(error_type.to_owned(), limit)]);
            let numbers: Vec<u32> = (asked(&server, &run).iter())
                .map(|attempt| attempt.attempt.get())
                .collect();
            assert_eq!(numbers, [1, 2], "{error_type}");
        });
    }
}

/// A hand-out leaves the limit of another attempt as it is where that comes sooner than its own.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents, its refund taking 300 seconds, is started; a second later a second such run is started, its refund taking 60 seconds; then a worker takes one job, with no wait.
///
/// Expected behavior:
/// - it is handed the first run's attempt;
/// - the task next wakes at the end of the second attempt's wait, 61 seconds on, and not at the limit of the first, 90 seconds after its hand-out.
#[test]
fn a_hand_out_leaves_a_sooner_limit_as_it_is() {
    let server = timed(300);
    let at = server.now();
    on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &case("thin_big")).await;
        let _ = runner.idle().await.unwrap();
        make_live(&server, 60);
        server.move_to(after(at, 1));
        let _ = server.start(&runner, &case("thin_big")).await;
        let _ = runner.idle().await.unwrap();
        let reply = runner.take(&shop(), &take_of(None, 1)).await.unwrap();
        let jobs: Vec<JobKey> = reply.jobs.into_iter().map(|job| job.key).collect();
        assert_eq!(jobs, [asked(&server, &run).remove(0).job]);
        let wake = runner.idle().await.unwrap();
        assert_eq!(wake, Some(after(at, 61)));
    });
}

/// A failure that the engine makes of an attempt at its limit, and that is not recorded, leaves the limit of another attempt as it is where that comes sooner than a minute on.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents, its refund taking 300 seconds, is started and its attempt handed out at once, and a second such run 10 seconds on; the store does not serve the record of the first attempt's failure, 90 seconds on; then the clock is moved to when the task next wakes.
///
/// Expected behavior:
/// - after the record that is not served, the task next wakes at the second attempt's limit, 100 seconds on, and not a minute on;
/// - `attempt.lost` is then recorded of each attempt, 100 seconds on.
#[test]
fn a_failure_that_is_not_recorded_leaves_a_sooner_limit_as_it_is() {
    let server = timed(300);
    let at = server.now();
    let refused = Plant::Settled(NotSettled::Unavailable);
    server.store.plant(Method::RecordSettled, 1, refused);
    on_one_thread(async {
        let (runner, _task) = server.going();
        let first = server.start(&runner, &case("thin_big")).await;
        assert_eq!(handed(&runner).await.len(), 1);
        server.move_to(after(at, 10));
        let second = server.start(&runner, &case("thin_big")).await;
        assert_eq!(handed(&runner).await.len(), 1);
        server.move_to(after(at, 90));
        let wake = runner.idle().await.unwrap();
        assert_eq!(made(&server, &first), Vec::new());
        assert_eq!(wake, Some(after(at, 100)));
        server.move_to(after(at, 100));
        let _ = runner.idle().await.unwrap();
        let lost = vec![("attempt.lost".to_owned(), after(at, 100))];
        assert_eq!(
            [made(&server, &first), made(&server, &second)],
            [lost.clone(), lost]
        );
    });
}

/// A failure that the engine makes of an attempt at its limit, and that is not recorded, is asked of the store again a minute on, where the limit of another attempt comes later than that.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents, its refund taking 300 seconds, is started and its attempt handed out at once; a second such run is started then, whose attempt waits 300 seconds for a worker; the store does not serve the record of the first attempt's failure, 90 seconds on; no worker calls, and the clock is moved a minute on.
///
/// Expected behavior:
/// - 90 seconds on, nothing is recorded of the first attempt;
/// - a minute later, `attempt.lost` is recorded of it, and nothing of the second.
#[test]
fn a_failure_that_is_not_recorded_is_asked_again_before_a_later_limit() {
    let server = timed(300);
    let at = server.now();
    let refused = Plant::Settled(NotSettled::Unavailable);
    server.store.plant(Method::RecordSettled, 1, refused);
    on_one_thread(async {
        let (runner, _task) = server.going();
        let first = server.start(&runner, &case("thin_big")).await;
        assert_eq!(handed(&runner).await.len(), 1);
        let second = server.start(&runner, &case("thin_big")).await;
        let _ = runner.idle().await.unwrap();
        server.move_to(after(at, 90));
        let _ = runner.idle().await.unwrap();
        assert_eq!(made(&server, &first), Vec::new());
        server.move_to(after(at, 150));
        let _ = runner.idle().await.unwrap();
        let lost = vec![("attempt.lost".to_owned(), after(at, 150))];
        assert_eq!(made(&server, &first), lost);
        assert_eq!(made(&server, &second), Vec::new());
    });
}
