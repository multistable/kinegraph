// SPDX-License-Identifier: Apache-2.0
//! The calls in a space that the server answers, and what they are answered over.
//!
//! The calls in a space are runs' `start` and `read`, the worker's `take`, `beat` and `settle`, and releases' `deploy`, each answered by its route once the judge admitted it, and only there: the one arm of an admitted call in a space hands each its principal, its space and its body. Every route is handed what the server holds once: releases' tables and runs', the map of checked graphs, the waiters of a held `read`, the server's clock and the local runner, the very values that the runner's task is handed, so that a step wakes a held `read` and a start reads the graphs that a step reads; and one count of the requests held open, which `read` and `take` count against (API §6).

use std::sync::Arc;

use access::Space;
use http_body_util::Full;
use hyper::Response;
use hyper::body::Bytes;
use listen::Holds;
use principals::Principal;
use release_calls::answer_deploy;
use run_calls::{answer_read, answer_start};
use runner_local::LocalRunner;
use runs_clock::SystemClock;
use serde_json::{Map, Value};
use starting::{CheckedGraphs, Waiters};
use worker_calls::{answer_beat, answer_settle, answer_take};

/// A call in a space that the program serves, by what answers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InSpace {
    /// runs' `start`.
    Start,
    /// runs' `read`.
    Read,
    /// The worker's `take`.
    Take,
    /// The worker's `beat`.
    Beat,
    /// The worker's `settle`.
    Settle,
    /// releases' `deploy`.
    Deploy,
}

/// What the calls in a space are answered over, each held once by the server: what the runner's task is handed, the runner, and the count of the requests held open.
pub(crate) struct Served {
    /// releases' tables in the store: what keeps the deployments, and says in which spaces something was deployed.
    pub(crate) releases: Arc<releases_sqlite::Tables>,
    /// runs' tables in the store: what keeps the runs.
    pub(crate) runs: Arc<runs_sqlite::Tables>,
    /// The map of checked graphs, which a start reads and the runner's steps read.
    pub(crate) graphs: Arc<CheckedGraphs>,
    /// The waiters of a held `read`, which a step or a hand-out of their run wakes.
    pub(crate) waiters: Arc<Waiters>,
    /// The server's clock.
    pub(crate) clock: Arc<SystemClock>,
    /// The local runner, through which a start is carried out and a worker's calls are answered.
    pub(crate) runner: LocalRunner,
    /// The count of the requests held open, which `read` and `take` count against (API §6).
    pub(crate) holds: Holds,
}

impl Served {
    /// Returns the answer of `call`, a call in `space` that the judge admitted, of `principal` with `body`, by its route.
    pub(crate) async fn answer(
        &self,
        call: InSpace,
        principal: &Principal,
        space: &Space,
        body: &Map<String, Value>,
    ) -> Response<Full<Bytes>> {
        let served = self;
        match call {
            InSpace::Start => {
                answer_start(
                    principal,
                    space,
                    body,
                    &*served.runs,
                    &*served.releases,
                    &served.graphs,
                    &served.runner,
                    &*served.clock,
                )
                .await
            }
            InSpace::Read => {
                let (runs, clock) = (&*served.runs, &*served.clock);
                answer_read(space, body, runs, &served.waiters, clock, &served.holds).await
            }
            InSpace::Take => answer_take(space, body, &served.runner, &served.holds).await,
            InSpace::Beat => answer_beat(space, body, &served.runner).await,
            InSpace::Settle => answer_settle(space, body, &served.runner).await,
            InSpace::Deploy => answer_deploy(space, body, &*served.releases).await,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::future::Future;
    use std::pin::{Pin, pin};
    use std::task::{Context, Poll, Waker};

    use access::Space;
    use http_body_util::{BodyExt as _, Full};
    use hyper::Response;
    use hyper::body::Bytes;
    use principals::Principal;
    use runner::cases;
    use serde_json::{Value, json};
    use settings::{Mode, Store};

    use super::{InSpace as Answered, Served};
    use crate::migrate::MOVES;
    use crate::serve::{Kept, served};

    /// Returns what the calls in a space are answered over a store in memory, made and moved by the program's moves, which holds `held` requests open at once, with the runner's task spawned on the runtime that the caller runs on.
    fn in_memory(held: usize) -> Served {
        let opened = store::served(&Store::Memory, MOVES, Mode::Development, store::BUSY).unwrap();
        let kept = Kept {
            runs: runs_sqlite::Tables::new(opened.further().unwrap()),
            releases: releases_sqlite::Tables::new(opened.connection),
        };
        let (served, task) = served(kept, held);
        drop(tokio::spawn(task.go_on()));
        served
    }

    /// Returns the status, the body read as JSON and the `Retry-After` of `answer`, the last empty where it has none.
    async fn read_back(answer: Response<Full<Bytes>>) -> (u16, Value, String) {
        let status = answer.status().as_u16();
        let after = answer.headers().get("retry-after");
        let after = after.map_or("", |value| value.to_str().unwrap()).to_owned();
        let bytes = answer.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&bytes).unwrap(), after)
    }

    /// Returns what the call `call` in `shop`, of the development identity with `body`, is answered by `served`.
    async fn asked(served: &Served, call: Answered, body: &Value) -> (u16, Value, String) {
        let shop: Space = "shop".parse().unwrap();
        let body = body.as_object().unwrap();
        read_back(
            served
                .answer(call, &Principal::development(), &shop, body)
                .await,
        )
        .await
    }

    /// Polls `asked` once, with a waker that wakes nothing.
    fn polled<F: Future>(asked: Pin<&mut F>) -> Poll<F::Output> {
        asked.poll(&mut Context::from_waker(Waker::noop()))
    }

    /// A `read` and a `take` that wait are counted against one number of requests held open (API §6): where a `take` holds the one request that there may be, a `read` that waits is refused for their number, and once the `take` is dropped, it is held.
    ///
    /// Scenario: what the calls are answered over is made over a store in memory that holds one request open at once, its runner's task spawned; as the development identity, the thin workflow of the runner port's cases is deployed in `shop` by `deploy`, a run of it is started by `start` with an order of 500 cents, and read once the runner is idle; a `take` of a kind that no run asks for, which waits a minute, is polled once; a `read` of the run past its record's number, which waits a minute, is asked; then the `take` is dropped, and the `read` is polled once again.
    ///
    /// Expected behavior:
    /// - the deployment is numbered 1, and the run is `started`;
    /// - the `take` is held, with no answer;
    /// - the `read` is answered at its first poll: 503 `unavailable`, with `Retry-After: 15`;
    /// - once the `take` is dropped, the `read` is held, with no answer.
    #[test]
    fn read_and_take_are_counted_against_one_number() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let served = in_memory(1);
            let thin = cases().into_iter().find(|case| case.name == "thin_big");
            let thin = thin.unwrap();
            let manifests: Vec<Value> = (thin.manifests.iter())
                .map(|text| serde_json::from_str(text).unwrap())
                .collect();
            let document: Value = serde_json::from_str(thin.document).unwrap();
            let deploy = json!({"workflows": [{"document": document}], "manifests": manifests});
            let start = json!({"workflow": "thin", "event": thin.event});

            let (deployed, deployment, _) = asked(&served, Answered::Deploy, &deploy).await;
            let (_, started, _) = asked(&served, Answered::Start, &start).await;
            let _idle = served.runner.idle().await.unwrap();
            let run = &started["run"];
            let (_, record, _) = asked(&served, Answered::Read, &json!({"run": run})).await;
            let take = json!({
                "protocol": 1,
                "name": "refunds-1",
                "build": "4fc4313",
                "kinds": ["shop.other@1"],
                "max_jobs": 1,
                "wait_seconds": 60,
            });
            let shop: Space = "shop".parse().unwrap();
            let dev = Principal::development();
            let mut taking =
                Box::pin(served.answer(Answered::Take, &dev, &shop, take.as_object().unwrap()));
            let held = polled(taking.as_mut()).is_pending();
            let waits = json!({"run": run, "after": record["number"], "wait_seconds": 60});
            let mut reading =
                pin!(served.answer(Answered::Read, &dev, &shop, waits.as_object().unwrap(),));
            let Poll::Ready(refused) = polled(reading.as_mut()) else {
                panic!("a read that waits past the requests held open is answered at once");
            };
            let refused = read_back(refused).await;
            drop(taking);
            let mut again =
                pin!(served.answer(Answered::Read, &dev, &shop, waits.as_object().unwrap(),));

            assert_eq!((deployed, &deployment["number"]), (200, &json!(1)));
            assert_eq!(started["verdict"], "started");
            assert!(held);
            assert_eq!(
                (refused.0, &refused.1["reason"], refused.2.as_str()),
                (503, &json!("unavailable"), "15")
            );
            assert!(polled(again.as_mut()).is_pending());
        });
    }
}
