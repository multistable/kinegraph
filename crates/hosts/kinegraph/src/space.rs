// SPDX-License-Identifier: Apache-2.0
//! The calls in a space that the server answers, and what they are answered over.
//!
//! The calls in a space are runs' `start`, `read` and `message`, the worker's `take`, `beat` and `settle`, and releases' `deploy`, `plan` and `deployment`, each answered by its route once the judge admitted it, and only there: the one arm of an admitted call in a space hands each its principal, its space and its body. A `deploy` is handed its principal's name and the server's clock, read once there, as the server takes the request and before the deployment is judged (deployments §5). Every route is handed what the server holds once: releases' tables and runs' in the store, of the kind that the settings name, the map of checked graphs, the waiters of a held `read`, the server's clock and its runner, the very values that the runner is handed, so that a step, or a write of a run's record, wakes a held `read`, and a start reads the graphs that a step reads; and one count of the requests held open, which `read` and `take` count against (API §6).
//!
//! The runner is the local runner or the Temporal runner, as the settings name it (local §1, temporal §1). A start is carried out by either, and a message is handed to either. The worker's three calls are the local runner's alone: a server of the Temporal runner serves none of them, so the judge refuses a request for one as `unknown_route` (API §7.1), and its arm, which no request reaches there, answers the same.

use std::sync::Arc;

use access::Space;
use http_body_util::Full;
use hyper::Response;
use hyper::body::Bytes;
use kept_deployments::KeptDeployments;
use kept_runs::KeptRuns;
use listen::Holds;
use output::Refusal;
use principals::Principal;
use release_calls::{answer_deploy, answer_deployment, answer_plan};
use requests::problem;
use run_calls::{answer_message, answer_read, answer_start};
use runner::{Clock as _, NotAnswered, Unavailable};
use runner_local::LocalRunner;
use runner_temporal::TemporalRunner;
use runs::{Message, MessageReply, RunId, ServerRunner};
use runs_clock::SystemClock;
use serde_json::{Map, Value};
use starting::{CheckedGraphs, Waiters};
use worker_calls::{answer_beat, answer_settle, answer_take};

use crate::serve::{Kept, Tables};

/// A call in a space that the program serves, by what answers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AnsweredInSpace {
    /// runs' `start`.
    Start,
    /// runs' `read`.
    Read,
    /// runs' `message`.
    Message,
    /// The worker's `take`.
    Take,
    /// The worker's `beat`.
    Beat,
    /// The worker's `settle`.
    Settle,
    /// releases' `deploy`.
    Deploy,
    /// releases' `plan`.
    Plan,
    /// releases' `deployment`.
    Deployment,
}

/// The runner that carries out the server's runs: one of the two, as the settings name it.
#[derive(Clone)]
pub(crate) enum Runner {
    /// The local runner, whose task goes on with the runs of the store, and which answers the worker's calls.
    Local(LocalRunner),
    /// The Temporal runner, which starts a run's program, and which its serving connects.
    Temporal(TemporalRunner),
}

impl Runner {
    /// Returns the runner's word.
    pub(crate) const fn word(&self) -> ServerRunner {
        match self {
            Self::Local(_) => ServerRunner::Local,
            Self::Temporal(_) => ServerRunner::Temporal,
        }
    }

    /// Returns the local runner, which answers the worker's calls, or none where the runner is the Temporal runner.
    pub(crate) const fn local(&self) -> Option<&LocalRunner> {
        match self {
            Self::Local(local) => Some(local),
            Self::Temporal(_) => None,
        }
    }
}

impl runner::Runner for Runner {
    /// Carries out the run `run` of `space` through the runner that it is.
    async fn carry_out(&self, space: &Space, run: &RunId) -> Result<(), Unavailable> {
        match self {
            Self::Local(local) => local.carry_out(space, run).await,
            Self::Temporal(temporal) => temporal.carry_out(space, run).await,
        }
    }

    /// Hands the run `run` of `space` the message `message` through the runner that it is.
    async fn message(
        &self,
        space: &Space,
        run: &RunId,
        message: Message,
    ) -> Result<MessageReply, NotAnswered> {
        match self {
            Self::Local(local) => local.message(space, run, message).await,
            Self::Temporal(temporal) => temporal.message(space, run, message).await,
        }
    }
}

/// What the calls in a space are answered over, each held once by the server: what the runner is handed, the runner, and the count of the requests held open.
pub(crate) struct Served {
    /// The store: releases' tables, which keep the deployments and say in which spaces something was deployed, and runs', which keep the runs.
    pub(crate) kept: Kept,
    /// The map of checked graphs, which a start and a message read, and the runner's steps.
    pub(crate) graphs: Arc<CheckedGraphs>,
    /// The waiters of a held `read`, which a step or a hand-out of their run wakes.
    pub(crate) waiters: Arc<Waiters>,
    /// The server's clock.
    pub(crate) clock: Arc<SystemClock>,
    /// The runner, through which a start is carried out and a message handed to its run, and, where it is the local runner, a worker's calls are answered.
    pub(crate) runner: Runner,
    /// The count of the requests held open, which `read` and `take` count against (API §6).
    pub(crate) holds: Holds,
}

impl Served {
    /// Returns the answer of `call`, a call in `space` that the judge admitted, of `principal` with `body`, by its route.
    pub(crate) async fn answer(
        &self,
        call: AnsweredInSpace,
        principal: &Principal,
        space: &Space,
        body: &Map<String, Value>,
    ) -> Response<Full<Bytes>> {
        match &self.kept {
            Kept::Sqlite(tables) => self.answer_over(tables, call, principal, space, body).await,
            Kept::Postgres(tables) => self.answer_over(tables, call, principal, space, body).await,
        }
    }

    /// Returns the answer of `call`, as [`Served::answer`] says, over `tables`, those of the server's store.
    async fn answer_over(
        &self,
        tables: &Tables<impl KeptDeployments, impl KeptRuns>,
        call: AnsweredInSpace,
        principal: &Principal,
        space: &Space,
        body: &Map<String, Value>,
    ) -> Response<Full<Bytes>> {
        let served = self;
        let (releases, runs) = (&*tables.releases, &*tables.runs);
        match call {
            AnsweredInSpace::Start => {
                answer_start(
                    principal,
                    space,
                    body,
                    runs,
                    releases,
                    &served.graphs,
                    &served.runner,
                    &*served.clock,
                )
                .await
            }
            AnsweredInSpace::Read => {
                let clock = &*served.clock;
                answer_read(space, body, runs, &served.waiters, clock, &served.holds).await
            }
            AnsweredInSpace::Message => {
                let (graphs, runner) = (&served.graphs, &served.runner);
                answer_message(principal, space, body, runs, releases, graphs, runner).await
            }
            AnsweredInSpace::Take => match served.runner.local() {
                Some(local) => answer_take(space, body, local, &served.holds).await,
                None => problem(Refusal::UnknownRoute),
            },
            AnsweredInSpace::Beat => match served.runner.local() {
                Some(local) => answer_beat(space, body, local).await,
                None => problem(Refusal::UnknownRoute),
            },
            AnsweredInSpace::Settle => match served.runner.local() {
                Some(local) => answer_settle(space, body, local).await,
                None => problem(Refusal::UnknownRoute),
            },
            AnsweredInSpace::Deploy => {
                let made_at = served.clock.now();
                answer_deploy(space, principal.name(), made_at, body, releases).await
            }
            AnsweredInSpace::Plan => answer_plan(space, body, releases).await,
            AnsweredInSpace::Deployment => answer_deployment(space, body, releases).await,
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
    use serde_json::{Value, json};

    use super::{AnsweredInSpace, Served};
    use crate::route::tests::settings;
    use crate::serve::{Going, served, store};

    /// Returns what the calls in a space are answered over a store in memory, as the server takes it from settings that name one, which holds `held` requests open at once, with the local runner, its task spawned on the runtime that the caller runs on.
    fn in_memory(held: usize) -> Served {
        let settings = settings(&[]);
        let (served, going) = served(store(&settings).unwrap(), held, settings.runner()).unwrap();
        let Going::Local(task) = going else {
            panic!("settings that name no runner name the local runner");
        };
        drop(tokio::spawn(task));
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
    async fn asked(served: &Served, call: AnsweredInSpace, body: &Value) -> (u16, Value, String) {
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
            let thin = runner::case("thin_big").unwrap();
            let manifests: Vec<Value> = (thin.manifests.iter())
                .map(|text| serde_json::from_str(text).unwrap())
                .collect();
            let document: Value = serde_json::from_str(thin.document).unwrap();
            let deploy = json!({"workflows": [{"document": document}], "manifests": manifests});
            let start = json!({"workflow": "thin", "event": thin.event});

            let (deployed, deployment, _) = asked(&served, AnsweredInSpace::Deploy, &deploy).await;
            let (_, started, _) = asked(&served, AnsweredInSpace::Start, &start).await;
            let _idle = served.runner.local().unwrap().idle().await.unwrap();
            let run = &started["run"];
            let (_, record, _) = asked(&served, AnsweredInSpace::Read, &json!({"run": run})).await;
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
            let mut taking = Box::pin(served.answer(
                AnsweredInSpace::Take,
                &dev,
                &shop,
                take.as_object().unwrap(),
            ));
            let held = polled(taking.as_mut()).is_pending();
            let waits = json!({"run": run, "after": record["number"], "wait_seconds": 60});
            let mut reading = pin!(served.answer(
                AnsweredInSpace::Read,
                &dev,
                &shop,
                waits.as_object().unwrap(),
            ));
            let Poll::Ready(refused) = polled(reading.as_mut()) else {
                panic!("a read that waits past the requests held open is answered at once");
            };
            let refused = read_back(refused).await;
            drop(taking);
            let mut again = pin!(served.answer(
                AnsweredInSpace::Read,
                &dev,
                &shop,
                waits.as_object().unwrap(),
            ));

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
