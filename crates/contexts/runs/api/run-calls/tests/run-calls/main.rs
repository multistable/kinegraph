// SPDX-License-Identifier: Apache-2.0
//! What runs' calls `start`, `read` and `message` reply (API §4, §6, §7.1), over the adapters in memory of `ports/kept-runs` and `ports/kept-deployments`, each made with a fault where a test asks for one, a store that answers nothing where a test asks for one, a runner that carries out every run and answers a message as it is told, and the runner port's clock that the test moves, each included by its path: a body held to its call's published schema before its type reads it, and a label's text to a value's bound; a start's reply and its refusals; a record's bytes and its refusals; a message's verdict and its refusals; and a `read` that waits, held open and counted among the requests held open. A request that a client sends is judged by access's judge in development mode, and answered as a server answers what the judge admits; each reply is read by `requests`' file of replies, included by its path.

extern crate access as kinegraph_access;
extern crate deployments as kinegraph_deployments;
extern crate graphs as kinegraph_graphs;
extern crate kept_deployments as kinegraph_kept_deployments;
extern crate kept_runs as kinegraph_kept_runs;
extern crate releases as kinegraph_releases;
extern crate runner as kinegraph_runner;
extern crate runs as kinegraph_runs;

#[cfg(test)]
mod bodies;
#[cfg(test)]
mod held;
#[cfg(test)]
#[path = "../../../../../releases/ports/kept-deployments/tests/kept-deployments/keeping.rs"]
mod keeping_deployments;
#[cfg(test)]
#[path = "../../../../ports/kept-runs/tests/kept-runs/keeping.rs"]
mod keeping_runs;
#[cfg(test)]
#[path = "../../../../../releases/domain/deployments/tests/deployments/kept_texts.rs"]
#[expect(
    dead_code,
    reason = "these tests keep revisions of documents that they write, with no manifest and none by `kept_written`"
)]
mod kept_texts;
#[cfg(test)]
mod messages;
#[cfg(test)]
#[path = "../../../../ports/runner/tests/runner/moved.rs"]
mod moved;
#[cfg(test)]
mod reads;
#[cfg(test)]
#[path = "../../../../../access/api/requests/tests/requests/replied.rs"]
#[expect(
    dead_code,
    reason = "these tests judge a request in development mode, sent with no listed credential"
)]
mod replied;
#[cfg(test)]
mod starts;

#[cfg(test)]
use std::future::{Future, ready};
#[cfg(test)]
use std::net::{Ipv4Addr, SocketAddr};
use std::pin::pin;
#[cfg(test)]
use std::sync::Mutex;
use std::task::{Context as TaskContext, Poll, Waker};

#[cfg(test)]
use access::Space;
#[cfg(test)]
use at_once::at_once;
#[cfg(test)]
use http_body_util::Full;
#[cfg(test)]
use hyper::body::Bytes;
#[cfg(test)]
use hyper::{Request, Response};
#[cfg(test)]
use kinegraph_run_calls::{MESSAGE, READ, START, answer_message, answer_read, answer_start};
#[cfg(test)]
use kinegraph_runner::{NotAnswered, Runner, Unavailable};
#[cfg(test)]
use kinegraph_runs::{Instant, Message, MessageReply, RunId};
#[cfg(test)]
use listen::Holds;
#[cfg(test)]
use principals::{Authorization, Gate, Listed, Mode, OwnAddresses, Principal};
#[cfg(test)]
use requests::{Calls, Judge};
#[cfg(test)]
use serde_json::{Map, Value, json};
#[cfg(test)]
use starting::{CheckedGraphs, Waiters};

#[cfg(test)]
use crate::held::{AT, HELD};
#[cfg(test)]
use crate::kept_texts::{document, kept};
#[cfg(test)]
use crate::moved::MovedClock;
#[cfg(test)]
use crate::replied::{BOUNDS, Replied, judged, on_one_thread, replied, shop};

/// A runner that carries out every run that it is asked to, answers each message as it is told, and keeps what it was handed.
#[cfg(test)]
struct Carried {
    /// What it answers a message.
    answer: Mutex<Result<MessageReply, NotAnswered>>,
    /// Each message that it was handed, with its space and its run, the first handed first.
    handed: Mutex<Vec<(Space, RunId, Message)>>,
}

#[cfg(test)]
impl Carried {
    /// Returns a runner that answers each message `answer`, until it is told another.
    fn answering(answer: Result<MessageReply, NotAnswered>) -> Self {
        Self {
            answer: Mutex::new(answer),
            handed: Mutex::default(),
        }
    }

    /// Answers each message after this `answer`.
    fn told(&self, answer: Result<MessageReply, NotAnswered>) {
        *self.answer.lock().unwrap() = answer;
    }

    /// Returns each message that it was handed since this was last asked, with its space and its run, the first handed first.
    fn handed(&self) -> Vec<(Space, RunId, Message)> {
        std::mem::take(&mut self.handed.lock().unwrap())
    }
}

#[cfg(test)]
impl Runner for Carried {
    fn carry_out(
        &self,
        _space: &Space,
        _run: &RunId,
    ) -> impl Future<Output = Result<(), Unavailable>> + Send {
        ready(Ok(()))
    }

    fn message(
        &self,
        space: &Space,
        run: &RunId,
        message: Message,
    ) -> impl Future<Output = Result<MessageReply, NotAnswered>> + Send {
        let handed = (space.clone(), run.clone(), message);
        self.handed.lock().unwrap().push(handed);
        ready(self.answer.lock().unwrap().clone())
    }
}

/// What the answers are handed: the two ports' adapters in memory, the map of checked graphs and the waiters, a runner that carries out every run and answers each message `admitted` until a test tells it another, a clock at [`AT`], the count of requests held open, and who asks.
#[cfg(test)]
struct Server {
    /// What keeps the runs: runs' adapter in memory.
    runs: keeping_runs::Keeping,
    /// What keeps the deployments: releases' adapter in memory.
    deployments: keeping_deployments::Keeping,
    /// The map of checked graphs.
    graphs: CheckedGraphs,
    /// The waiters of held reads.
    waiters: Waiters,
    /// The runner.
    runner: Carried,
    /// The clock.
    clock: MovedClock,
    /// How many requests are held open.
    holds: Holds,
    /// Who asks each call that a test answers itself: the development identity, but where the test names another.
    principal: Principal,
}

#[cfg(test)]
impl Server {
    /// Returns a server over `runs` and `deployments`, which holds `held` requests open at once.
    fn over(
        runs: keeping_runs::Keeping,
        deployments: keeping_deployments::Keeping,
        held: usize,
    ) -> Self {
        Self {
            runs,
            deployments,
            graphs: CheckedGraphs::default(),
            waiters: Waiters::default(),
            runner: Carried::answering(Ok(MessageReply::Admitted)),
            clock: MovedClock::new(instant(AT)),
            holds: Holds::new(held),
            principal: gate().principal(Authorization::Absent, None).unwrap(),
        }
    }

    /// Returns a server with no fault, of which no space has anything live.
    fn empty() -> Self {
        Self::over(
            keeping_runs::Keeping::default(),
            keeping_deployments::Keeping::default(),
            HELD,
        )
    }

    /// Returns a server with no fault whose space `shop` has `orders` live: a start, then a transform that gives 1; and which holds `held` requests open at once.
    fn shop(held: usize) -> Self {
        let server = Self::over(
            keeping_runs::Keeping::default(),
            keeping_deployments::Keeping::default(),
            held,
        );
        let orders = kept("orders", &document("orders", &json!(1)).to_string(), &[]);
        server.deployments.deploy(&shop(), &[orders]);
        server
    }

    /// Returns the reply to `start` in `shop` of the development identity with `body`, which it answers at once.
    fn start(&self, body: &Value) -> Replied {
        replied(at_once(self.answer_start(&shop(), body.as_object().unwrap())).unwrap())
    }

    /// Returns the `start` in `space` of the development identity with `body`, not yet asked.
    fn answer_start<'a>(
        &'a self,
        space: &'a Space,
        body: &'a Map<String, Value>,
    ) -> impl Future<Output = Response<Full<Bytes>>> + 'a {
        answer_start(
            &self.principal,
            space,
            body,
            &self.runs,
            &self.deployments,
            &self.graphs,
            &self.runner,
            &self.clock,
        )
    }

    /// Returns the run that a start of `orders` in `shop` with no key makes.
    fn started(&self) -> String {
        let reply = self.start(&json!({"workflow": "orders"})).json();
        assert_eq!(reply["verdict"], "started");
        reply["run"].as_str().unwrap().to_owned()
    }

    /// Returns the reply to `read` in `shop` with `body`, which it answers at once.
    fn read(&self, body: &Value) -> Replied {
        replied(at_once(self.answer_read(&shop(), body.as_object().unwrap())).unwrap())
    }

    /// Returns the reply to `read` in `shop` with `body` where it is answered at its first poll, and pending where it waits: what counted it as held open is dropped here.
    fn read_once(&self, body: &Value) -> Poll<Replied> {
        let space = shop();
        let asked = pin!(self.answer_read(&space, body.as_object().unwrap()));
        asked
            .poll(&mut TaskContext::from_waker(Waker::noop()))
            .map(replied)
    }

    /// Returns the `read` in `space` with `body`, not yet asked.
    fn answer_read<'a>(
        &'a self,
        space: &'a Space,
        body: &'a Map<String, Value>,
    ) -> impl Future<Output = Response<Full<Bytes>>> + 'a {
        answer_read(
            space,
            body,
            &self.runs,
            &self.waiters,
            &self.clock,
            &self.holds,
        )
    }
}

#[cfg(test)]
impl Server {
    /// Returns the reply to `message` in `shop` of the server's principal with `body`, which it answers at once.
    fn message(&self, body: &Value) -> Replied {
        replied(at_once(self.answer_message(&shop(), body.as_object().unwrap())).unwrap())
    }

    /// Returns the `message` in `space` of the server's principal with `body`, not yet asked.
    fn answer_message<'a>(
        &'a self,
        space: &'a Space,
        body: &'a Map<String, Value>,
    ) -> impl Future<Output = Response<Full<Bytes>>> + 'a {
        answer_message(
            &self.principal,
            space,
            body,
            &self.runs,
            &self.deployments,
            &self.graphs,
            &self.runner,
        )
    }
}

/// Returns what knows the credentials of a server in development mode on `127.0.0.1:5464`, which lists none.
#[cfg(test)]
fn gate() -> Gate {
    Gate {
        listed: Listed::new([]).unwrap(),
        mode: Mode::Development(OwnAddresses::local(SocketAddr::from((
            Ipv4Addr::LOCALHOST,
            5464,
        )))),
    }
}

/// What a server answers what access's judge admits by: one of runs' three calls.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    /// `start`.
    Start,
    /// `read`.
    Read,
    /// `message`.
    Message,
}

/// Returns the reply to the request of `body` sent to `path` with `POST` and no credential, judged by access's judge in development mode over runs' three calls, and answered by `server` as a server answers what the judge admits.
#[cfg(test)]
fn sent(server: &Server, path: &str, body: &str) -> Replied {
    let calls: Calls<Asked, ()> = Calls::new(
        [
            (START, Asked::Start),
            (READ, Asked::Read),
            (MESSAGE, Asked::Message),
        ],
        [],
    );
    let judge = Judge::new(calls, gate(), BOUNDS);
    let request = Request::post(path)
        .body(Full::<Bytes>::from(body.to_owned()))
        .unwrap();
    on_one_thread(judged(
        &judge,
        request,
        async |answered, principal, space, body| match answered {
            Asked::Start => {
                answer_start(
                    &principal,
                    &space,
                    &body,
                    &server.runs,
                    &server.deployments,
                    &server.graphs,
                    &server.runner,
                    &server.clock,
                )
                .await
            }
            Asked::Read => server.answer_read(&space, &body).await,
            Asked::Message => {
                answer_message(
                    &principal,
                    &space,
                    &body,
                    &server.runs,
                    &server.deployments,
                    &server.graphs,
                    &server.runner,
                )
                .await
            }
        },
    ))
}

/// Returns the instant that `text` writes.
#[cfg(test)]
fn instant(text: &str) -> Instant {
    text.parse().unwrap()
}

/// What `answer_start`, `answer_read` and `answer_message` give is a future that can be sent to another thread, over ports whose adapters can be shared between threads.
///
/// Scenario: a `start`, a `read` that waits and a `message`, each over the server's adapters, are handed to a function that takes a value that can be sent.
///
/// Expected behavior:
/// - it compiles; and each is dropped unasked.
#[test]
fn what_the_answers_give_can_be_sent_between_threads() {
    fn sent<T: Send>(_: T) {}
    let server = Server::empty();
    let space = shop();
    let start = json!({"workflow": "orders"});
    let read = json!({"run": "r", "after": 1, "wait_seconds": 1});
    let message = json!({"run": "r", "id": "m", "receive": "paid", "payload": null});
    sent(server.answer_start(&space, start.as_object().unwrap()));
    sent(server.answer_read(&space, read.as_object().unwrap()));
    sent(server.answer_message(&space, message.as_object().unwrap()));
}
