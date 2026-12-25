// SPDX-License-Identifier: Apache-2.0
//! The limits of the attempts that workers are handed (worker §4, local §4): before it answers a `take`, a `settle` or a `beat` of an instant, the task settles as failed, with `attempt.lost`, `attempt.timed_out` or `attempt.no_worker`, each attempt whose first limit came at or before it, so a `settle` and a `take` at that instant find the attempt ended, and while a failure that it makes of one is not recorded, each of the three is unavailable; and the task wakes of itself at each limit, and not before.

use std::num::NonZeroU32;
use std::time::Duration;

use at_once::at_once;
use kept_live_runs::{KeptLiveRuns, NotSettled};
use kinegraph_runner::Unavailable;
use kinegraph_runner_local::{LocalRunner, NotAnswered};
use runs::{
    Beat, BeatReply, BeatVerdict, Command, Instant, Job, JobKey, Occurrence, RunId, Settle,
};
use runs::{SettleReply, Settled, Settlement};
use serde_json::{Value, json};

use crate::driver::{handed, take};
use crate::plants::{Method, Plant};
use crate::{Server, case, on_one_thread, shop, workflow_of};

/// Returns a server over empty tables, in whose space `shop` the thin workflow is live with `timeout` seconds for an attempt at its refund.
pub(crate) fn timed(timeout: u32) -> Server {
    let server = Server::new();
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
    server
}

/// Returns the instant `seconds` after `at`.
pub(crate) fn after(at: Instant, seconds: u64) -> Instant {
    at.later_by(Duration::from_secs(seconds))
}

/// Returns each failure that the engine made of an attempt of `run` on `server`, as the tables hold the run's occurrences: its error type and the instant at which it was recorded, in the order recorded.
pub(crate) fn made(server: &Server, run: &RunId) -> Vec<(String, Instant)> {
    let occurrences = at_once(server.store.tables().occurrences(&shop(), run));
    (occurrences.unwrap().unwrap().recorded.into_iter())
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

/// Returns the number of each attempt of `run` that a step kept on `server` asked for, in the order asked.
pub(crate) fn asked(server: &Server, run: &RunId) -> Vec<u32> {
    (server.store.written().into_iter())
        .filter(|written| written.method == Method::Step && written.run == *run)
        .flat_map(|written| written.commands)
        .filter_map(|command| match command {
            Command::Run(attempt) => Some(attempt.attempt.get()),
            Command::SetTimer { key: _, at: _ } | Command::Finish { key: _, ended: _ } => None,
        })
        .collect()
}

/// Returns the `settle` of `job` with `settlement`.
pub(crate) fn settle_of(job: &Job, settlement: Settlement) -> Settle {
    Settle {
        key: job.key.clone(),
        attempt: job.attempt,
        settlement,
    }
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
            let answer = runner
                .settle(&shop(), &settle_of(&jobs[0], settlement))
                .await;
            assert_eq!(answer, Ok(SettleReply::Ended), "{error_type}");
            let failed = vec![(error_type.to_owned(), after(at, seconds))];
            assert_eq!(made(&server, &run), failed);
        });
    }
}

/// While the failure that the engine makes of an attempt at its limit is not recorded, a `beat`, a `settle` and a `take` are answered unavailable, and nothing of the worker's is recorded; the task reads the limits again at most a minute later, and then records the failure.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents, its refund taking 300 seconds, is started and its attempt handed out at once; 90 seconds on, as its 90 seconds with no beat come, the store does not serve the record of the failure that the engine makes of it, and the worker beats it, settles it with the refund's result and takes; then the clock is moved a minute on and the worker beats it again.
///
/// Expected behavior:
/// - the beat, the settle and the take are each answered unavailable, and the tables keep no settlement of the run;
/// - a minute on, `attempt.lost` is recorded, and the beat is answered `stop`.
#[test]
fn a_worker_s_calls_are_unavailable_while_the_failure_of_a_limit_is_not_recorded() {
    let server = timed(300);
    let at = server.now();
    let refused = Plant::Settled(NotSettled::Unavailable);
    server.store.plant(Method::RecordSettled, 1, refused);
    on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &case("thin_big")).await;
        let job = handed(&runner).await.remove(0);
        server.move_to(after(at, 90));
        assert_eq!(
            beat(&runner, &job.key, job.attempt).await,
            Err(NotAnswered::Unavailable)
        );
        let result = Settlement::Result(json!({"refund_id": "r-1"}));
        let answer = runner.settle(&shop(), &settle_of(&job, result)).await;
        assert_eq!(answer, Err(NotAnswered::Unavailable));
        let reply = runner.take(&shop(), &take(None)).await;
        assert_eq!(reply, Err(Unavailable));
        let settled = (server.store.written().into_iter())
            .filter(|written| written.method == Method::RecordSettled && written.run == run);
        assert_eq!(settled.count(), 0);
        server.move_to(after(at, 150));
        assert_eq!(
            beat(&runner, &job.key, job.attempt).await,
            Ok(BeatVerdict::Stop)
        );
        let lost = vec![("attempt.lost".to_owned(), after(at, 150))];
        assert_eq!(made(&server, &run), lost);
    });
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
            assert_eq!(asked(&server, &run), vec![1, 2], "{error_type}");
        });
    }
}
