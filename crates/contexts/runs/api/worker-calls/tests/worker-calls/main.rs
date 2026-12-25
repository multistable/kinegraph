// SPDX-License-Identifier: Apache-2.0
//! What the worker's calls `take`, `beat` and `settle` reply (API §3, §4, §6, §7.1), each test on tokio's runtime of one thread, on which the local runner's task is spawned as a host spawns it: over runs' tables in SQLite in memory, and releases' tables in SQLite in memory, in whose space `shop` the thin workflow of the runner port's cases is deployed; a run of it started by starting's `start`, so that its refund's attempt is open; and a clock of the tests' own that stands still. A body judged by its protocol, then held to its call's definition in the worker's published schema before its type reads it; each reply; its refusals, of a runner whose task has ended and of an attempt that runs' tables cannot read back, planted by SQL; and a `take` that waits, held open and counted among the requests held open. A request that a client sends is judged by access's judge in production mode, over the listed credentials of a worker and of a viewer, and answered as a server answers what the judge admits.

#[cfg(test)]
mod beats;
#[cfg(test)]
mod bodies;
#[cfg(test)]
mod settles;
#[cfg(test)]
mod takes;
#[cfg(test)]
mod unanswered;

#[cfg(test)]
use std::future::{Future, pending};
#[cfg(test)]
use std::sync::Arc;
#[cfg(test)]
use std::time::Duration;

#[cfg(test)]
use access::{Role, Space};
#[cfg(test)]
use at_once::at_once;
#[cfg(test)]
use http_body_util::{BodyExt as _, Full};
#[cfg(test)]
use hyper::body::Bytes;
#[cfg(test)]
use hyper::header::HeaderMap;
#[cfg(test)]
use hyper::{Request, Response};
#[cfg(test)]
use kinegraph_worker_calls::{BEAT, SETTLE, TAKE, answer_beat, answer_settle, answer_take};
#[cfg(test)]
use listen::{Bounds, Holds};
#[cfg(test)]
use principals::{Gate, Listed, ListedCredential, Mode, Spaces};
#[cfg(test)]
use releases::{Deploy, StatedWorkflow};
#[cfg(test)]
use requests::{Admitted, Calls, Judge, Judged, problem};
#[cfg(test)]
use runner::{Case, Clock, cases};
#[cfg(test)]
use runner_local::LocalRunner;
#[cfg(test)]
use runs::{Instant, RunId, Start};
#[cfg(test)]
use serde_json::{Map, Value, json};
#[cfg(test)]
use sha2::{Digest as _, Sha256};
#[cfg(test)]
use sqlite::{Connection, forward, memory};
#[cfg(test)]
use starting::{CheckedGraphs, Waiters, start};

/// The instant at which a server's clock stands.
#[cfg(test)]
const AT: &str = "2026-12-24T21:00:00Z";

/// How many requests a server holds open at once, unless a test says otherwise.
#[cfg(test)]
const HELD: usize = 4;

/// The listener's bounds, within which the judge reads a body off.
#[cfg(test)]
const BOUNDS: Bounds = Bounds {
    head: 16_384,
    head_time: Duration::from_secs(1),
    body: 4_096,
    body_time: Duration::from_secs(1),
    connections: 1,
    drain_time: Duration::from_secs(1),
};

/// A clock that stands at one instant: a wait of an instant that has come ends at its first poll, and a wait of a later one never ends.
#[cfg(test)]
struct Still(Instant);

#[cfg(test)]
impl Clock for Still {
    fn now(&self) -> Instant {
        self.0
    }

    fn until(&self, at: Instant) -> impl Future<Output = ()> + Send {
        let come = at <= self.0;
        async move {
            if !come {
                pending::<()>().await;
            }
        }
    }
}

/// What the answers are handed, as a host hands them: runs' tables and releases', each in SQLite in memory, in whose space `shop` the thin workflow is deployed; the map of checked graphs and the waiters; a clock at [`AT`]; the local runner; and the count of requests held open.
#[cfg(test)]
struct Server {
    /// What keeps the runs and the live runs.
    runs: Arc<runs_sqlite::Tables>,
    /// What keeps the deployments.
    deployments: Arc<releases_sqlite::Tables>,
    /// The map of checked graphs.
    graphs: Arc<CheckedGraphs>,
    /// The clock.
    clock: Arc<Still>,
    /// The local runner.
    runner: LocalRunner,
    /// How many requests are held open.
    holds: Holds,
}

/// Whether a server's runner's task is spawned.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Going {
    /// It is spawned on the runtime, and carries out what it is asked.
    Spawned,
    /// It was dropped before it was spawned: the task has ended.
    Ended,
}

#[cfg(test)]
impl Server {
    /// Returns a server over `runs`, a database in memory that runs' move has moved, in whose space `shop` the thin workflow is deployed, which holds `held` requests open at once, and whose task is spawned or has ended as `going` says.
    async fn over(runs: Connection, held: usize, going: Going) -> Self {
        let deployments = releases_sqlite::Tables::new(moved(releases_sqlite::MAKE_TABLES));
        deploying::deploy(&deployments, &shop(), &thin_deployed())
            .await
            .unwrap();
        let (runs, deployments) = (
            Arc::new(runs_sqlite::Tables::new(runs)),
            Arc::new(deployments),
        );
        let (graphs, clock) = (
            Arc::new(CheckedGraphs::default()),
            Arc::new(Still(AT.parse().unwrap())),
        );
        let (runner, task) = LocalRunner::new(
            Arc::clone(&runs),
            Arc::clone(&deployments),
            Arc::clone(&graphs),
            Arc::new(Waiters::default()),
            Arc::clone(&clock),
        );
        match going {
            Going::Spawned => drop(tokio::spawn(task.go_on())),
            Going::Ended => drop(task),
        }
        Self {
            runs,
            deployments,
            graphs,
            clock,
            runner,
            holds: Holds::new(held),
        }
    }

    /// Returns a server over empty tables, which holds [`HELD`] requests open at once, and whose task is spawned.
    async fn new() -> Self {
        Self::over(moved(runs_sqlite::MAKE_TABLES), HELD, Going::Spawned).await
    }

    /// Returns a server over empty tables, which holds `held` requests open at once, and whose task is spawned.
    async fn holding(held: usize) -> Self {
        Self::over(moved(runs_sqlite::MAKE_TABLES), held, Going::Spawned).await
    }

    /// Starts a run of the thin workflow in `shop`, with an order of 500 cents, by starting's `start`, which hands it to the runner; and returns its id once the runner is idle, its refund's first attempt open.
    async fn started(&self) -> RunId {
        let body: Start =
            serde_json::from_value(json!({"workflow": "thin", "event": {"cents": 500}})).unwrap();
        let reply = start(
            &*self.runs,
            &*self.deployments,
            &self.graphs,
            &self.runner,
            &*self.clock,
            &shop(),
            "ci-bot",
            &body,
        )
        .await
        .unwrap();
        let _ = self.runner.idle().await.unwrap();
        reply.run
    }

    /// Returns the `take` in `shop` with `body`, not yet asked.
    fn answer_take<'a>(
        &'a self,
        space: &'a Space,
        body: &'a Map<String, Value>,
    ) -> impl Future<Output = Response<Full<Bytes>>> + 'a {
        answer_take(space, body, &self.runner, &self.holds)
    }

    /// Returns the reply to `take` in `shop` with `body`.
    async fn take(&self, body: &Value) -> Replied {
        replied(self.answer_take(&shop(), body.as_object().unwrap()).await)
    }

    /// Returns the reply to `beat` in `shop` with `body`.
    async fn beat(&self, body: &Value) -> Replied {
        replied(answer_beat(&shop(), body.as_object().unwrap(), &self.runner).await)
    }

    /// Returns the reply to `settle` in `shop` with `body`.
    async fn settle(&self, body: &Value) -> Replied {
        replied(answer_settle(&shop(), body.as_object().unwrap(), &self.runner).await)
    }

    /// Returns the jobs that a `take` that waits for nothing is handed, as its reply writes them.
    async fn handed(&self) -> Vec<Value> {
        let reply = self.take(&taken(None)).await;
        assert_eq!(reply.status, 200);
        reply.json()["jobs"].as_array().unwrap().clone()
    }
}

/// Returns a database in memory with `moved`, one context's move, made in it.
#[cfg(test)]
fn moved(move_of: &str) -> Connection {
    let mut connection = memory().unwrap();
    forward(&mut connection, &[move_of]).unwrap();
    connection
}

/// Returns the runner port's case `thin_big`: the thin workflow, with an order of 500 cents.
#[cfg(test)]
fn thin() -> Case {
    cases()
        .into_iter()
        .find(|case| case.name == "thin_big")
        .unwrap()
}

/// Returns the body of a deployment of the thin workflow, with the manifest of its refund.
#[cfg(test)]
fn thin_deployed() -> Deploy {
    let object = |text: &str| serde_json::from_str::<Map<String, Value>>(text).unwrap();
    let case = thin();
    Deploy {
        workflows: vec![StatedWorkflow::Document {
            document: object(case.document),
        }],
        manifests: Some(case.manifests.iter().map(|text| object(text)).collect()),
    }
}

/// Returns the body of a worker's `take` of `shop.refund@1`, of as many as 10 jobs, which waits `wait` seconds where it is given.
#[cfg(test)]
fn taken(wait: Option<u8>) -> Value {
    let mut body = json!({
        "protocol": 1,
        "name": "refunds-1",
        "build": "4fc4313",
        "kinds": ["shop.refund@1"],
        "max_jobs": 10,
    });
    if let Some(wait) = wait {
        body["wait_seconds"] = json!(wait);
    }
    body
}

/// Returns the body of a worker's `beat` of `job`, as a `take`'s reply writes it.
#[cfg(test)]
fn beating(job: &Value) -> Value {
    json!({"protocol": 1, "key": job["key"], "attempt": job["attempt"]})
}

/// Returns the body of a worker's `settle` of `job`, as a `take`'s reply writes it, with `settlement`, an object of a `result` or a `failure`.
#[cfg(test)]
fn settling(job: &Value, settlement: &Value) -> Value {
    let mut body = beating(job);
    for (member, value) in settlement.as_object().unwrap() {
        body[member] = value.clone();
    }
    body
}

/// Runs `test` to its end on a runtime of one thread with a timer, on which each runner's task is spawned; what is still spawned is dropped with the runtime.
#[cfg(test)]
fn on_one_thread<T>(test: impl Future<Output = T>) -> T {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    runtime.block_on(test)
}

/// Returns the listed credential of `role` for `shop`, of the listed form: 43 characters.
#[cfg(test)]
fn credential(role: Role) -> String {
    format!("{:_<43}", format!("{}-shop", role.name()))
}

/// Returns what knows the credentials of a server in production mode, which lists one for `shop` of a worker and one of a viewer.
#[cfg(test)]
fn gate() -> Gate {
    let listed = [Role::Worker, Role::Viewer].map(|role| ListedCredential {
        name: format!("{}-shop", role.name()),
        role,
        spaces: Spaces::One(shop()),
        sha256: Sha256::digest(credential(role).as_bytes()).into(),
    });
    Gate {
        listed: Listed::new(listed).unwrap(),
        mode: Mode::Production,
    }
}

/// What a server answers what access's judge admits by: one of the worker's three calls.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    /// `take`.
    Take,
    /// `beat`.
    Beat,
    /// `settle`.
    Settle,
}

/// Returns the reply to the request of `body` sent to the call `call` in `shop` with `POST` and the credential of `role`, judged by access's judge in production mode over the worker's three calls, and answered by `server` as a server answers what the judge admits.
#[cfg(test)]
async fn sent(server: &Server, call: &str, role: Role, body: &str) -> Replied {
    let calls: Calls<Asked, ()> = Calls::new(
        [
            (TAKE, Asked::Take),
            (BEAT, Asked::Beat),
            (SETTLE, Asked::Settle),
        ],
        [],
    );
    let judge = Judge::new(calls, gate(), BOUNDS);
    let (head, body) = Request::post(format!("/v1/spaces/shop/runs/{call}"))
        .header("authorization", format!("Bearer {}", credential(role)))
        .header("content-type", "application/json")
        .body(Full::<Bytes>::from(body.to_owned()))
        .unwrap()
        .into_parts();
    let reply = match judge.judge(&head, body).await.unwrap() {
        Judged::Refused(refusal) => problem(refusal),
        Judged::Admitted(Admitted::InSpace {
            answered,
            principal: _,
            space,
            body,
        }) => match answered {
            Asked::Take => server.answer_take(&space, &body).await,
            Asked::Beat => answer_beat(&space, &body, &server.runner).await,
            Asked::Settle => answer_settle(&space, &body, &server.runner).await,
        },
        Judged::Admitted(Admitted::Outside {
            answered: (),
            principal: _,
            body: _,
        }) => problem(output::Refusal::UnknownRoute),
    };
    replied(reply)
}

/// A reply, as a test reads it.
#[cfg(test)]
#[derive(Clone, Debug)]
struct Replied {
    /// Its status.
    status: u16,
    /// Its headers.
    headers: HeaderMap,
    /// Its body.
    body: Vec<u8>,
}

#[cfg(test)]
impl Replied {
    /// Returns its body, read as JSON.
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap()
    }

    /// Returns the reason of a problem, and its details.
    fn problem(&self) -> (String, Value) {
        let problem = self.json();
        assert_eq!(
            self.headers["content-type"], "application/problem+json",
            "{problem}"
        );
        assert_eq!(problem["status"], self.status, "{problem}");
        (
            problem["reason"].as_str().unwrap().to_owned(),
            problem["details"].clone(),
        )
    }
}

/// Returns `reply` as a test reads it.
#[cfg(test)]
fn replied(reply: Response<Full<Bytes>>) -> Replied {
    let (parts, body) = reply.into_parts();
    let body = at_once(body.collect())
        .unwrap()
        .unwrap()
        .to_bytes()
        .to_vec();
    Replied {
        status: parts.status.as_u16(),
        headers: parts.headers,
        body,
    }
}

/// Returns the space `shop`.
#[cfg(test)]
fn shop() -> Space {
    "shop".parse().unwrap()
}

/// What `answer_take`, `answer_beat` and `answer_settle` give is a future that can be sent to another thread, so that a host serves each on a runtime of many threads.
///
/// Scenario: a `take` that waits, a `beat` and a `settle`, each over a server's runner and its count of requests held open, are handed to a function that takes a value that can be sent.
///
/// Expected behavior:
/// - it compiles; and each is dropped unasked.
#[test]
fn what_the_answers_give_can_be_sent_between_threads() {
    fn sent<T: Send>(_: T) {}
    on_one_thread(async {
        let server = Server::new().await;
        let space = shop();
        let (take, job) = (taken(Some(1)), json!({"key": "k", "attempt": 1}));
        let (beat, settle) = (
            beating(&job),
            settling(&job, &json!({"result": {"refund_id": "r1"}})),
        );
        sent(server.answer_take(&space, take.as_object().unwrap()));
        sent(answer_beat(
            &space,
            beat.as_object().unwrap(),
            &server.runner,
        ));
        sent(answer_settle(
            &space,
            settle.as_object().unwrap(),
            &server.runner,
        ));
    });
}
