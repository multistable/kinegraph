// SPDX-License-Identifier: Apache-2.0
//! What a worker's `settle` is answered (local §4, worker §3): `accepted` once the settlement is recorded; `unknown` where the store holds no such attempt of the space, or the attempt was never handed out; `ended` where the attempt has ended; and unavailable where the store did not serve the call.

use kept_live_runs::{NotRead, NotSettled};
use kinegraph_runner::Unavailable;
use runs::{Command, JobKey, Settle, SettleReply, Settlement};
use serde_json::json;

use crate::driver::handed;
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
