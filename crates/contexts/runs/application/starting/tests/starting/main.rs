// SPDX-License-Identifier: Apache-2.0
//! What runs' `start`, `read` and `message` answer (API §6, §7.1; starts §2, §3; record §7), over the adapters in memory of `ports/kept-runs` and `ports/kept-deployments`, each in a thin wrapper that counts its calls and plants a fault, a runner that the test tells how to answer, and the runner port's clock that the test moves, which goes on by a millisecond at each `now`: a start judged in the order of the page and kept whole with its record, one refused or answered with the run that its key names, and what each port's fault gives; a record read whole or after a number, and a held read, answered at once, when a write past its number is told, or when its time is up; a message handed to the runner, and one that is answered with the runner not asked; and the map of checked graphs, which holds a revision's graph once a space has checked it.

extern crate access as kinegraph_access;
extern crate deployments as kinegraph_deployments;
extern crate graphs as kinegraph_graphs;
extern crate kept_deployments as kinegraph_kept_deployments;
extern crate kept_runs as kinegraph_kept_runs;
extern crate releases as kinegraph_releases;
extern crate runner as kinegraph_runner;
extern crate runs as kinegraph_runs;

#[cfg(test)]
mod checked_graphs;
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
mod planted;
#[cfg(test)]
mod reads;
#[cfg(test)]
mod said;
#[cfg(test)]
mod start_faults;
#[cfg(test)]
mod starts;

#[cfg(test)]
use std::future::Future;

#[cfg(test)]
use access::Space;
#[cfg(test)]
use at_once::at_once;
#[cfg(test)]
use kinegraph_deployments::Kept;
#[cfg(test)]
use kinegraph_runs::{Instant, MessageReply, Read, RunId, Start, StartReply, StartVerdict};
#[cfg(test)]
use kinegraph_starting::{CheckedGraphs, NotReplied, NotStarted, Waiters, message, read, start};
#[cfg(test)]
use serde_json::{Value, json};

#[cfg(test)]
use crate::kept_texts::{document, kept};
#[cfg(test)]
use crate::planted::{Deployments, Runs, Ticking, Told};

/// The instant at which a server's clock stands until a test moves it or asks it the time.
#[cfg(test)]
const AT: &str = "2026-12-22T09:30:00.25Z";

/// The name of the principal that starts each run and sends each message.
#[cfg(test)]
const PRINCIPAL: &str = "ci-bot";

/// What the use cases are handed: what keeps the runs and the deployments, each with no fault until a test plants one, the map of checked graphs and the waiters, a runner that carries every run out until it is told otherwise, and a clock at [`AT`].
#[cfg(test)]
struct Server {
    /// What keeps the runs: runs' adapter in memory, in its wrapper.
    runs: Runs,
    /// What keeps the deployments: releases' adapter in memory, in its wrapper.
    deployments: Deployments,
    /// The map of checked graphs.
    graphs: CheckedGraphs,
    /// The waiters of held reads.
    waiters: Waiters,
    /// The runner.
    runner: Told,
    /// The clock.
    clock: Ticking,
}

#[cfg(test)]
impl Default for Server {
    fn default() -> Self {
        Self {
            runs: Runs::default(),
            deployments: Deployments::default(),
            graphs: CheckedGraphs::default(),
            waiters: Waiters::default(),
            runner: Told::default(),
            clock: Ticking::new(instant(AT)),
        }
    }
}

#[cfg(test)]
impl Server {
    /// Returns a server whose space `shop` has `orders` live: a start, then a transform that gives 1.
    fn shop() -> (Self, Kept) {
        let server = Self::default();
        let orders = kept("orders", &document("orders", &json!(1)).to_string(), &[]);
        server
            .deployments
            .deploy(&shop(), std::slice::from_ref(&orders));
        (server, orders)
    }

    /// Returns what `start` answers in `space` to the body `body`, which it answers at once.
    fn start(&self, space: &Space, body: Value) -> Result<StartReply, NotStarted> {
        let body: Start = serde_json::from_value(body).unwrap();
        at_once(start(
            &self.runs,
            &self.deployments,
            &self.graphs,
            &self.runner,
            &self.clock,
            space,
            PRINCIPAL,
            &body,
        ))
        .unwrap()
    }

    /// Returns the run that a start of `orders` in `shop` with no key makes.
    fn started(&self) -> RunId {
        let reply = self.start(&shop(), json!({"workflow": "orders"})).unwrap();
        assert_eq!(reply.verdict, StartVerdict::Started);
        reply.run
    }

    /// Returns the `read` of the body `body` in `space`, not yet asked.
    fn read<'a>(
        &'a self,
        space: &'a Space,
        body: &'a Read,
    ) -> impl Future<Output = Result<String, NotReplied>> + 'a {
        read(&self.runs, &self.waiters, &self.clock, space, body)
    }

    /// Returns what `read` answers in `space` to the body `body`, which it answers at once, read as JSON.
    fn read_now(&self, space: &Space, body: Value) -> Result<Value, NotReplied> {
        let body: Read = serde_json::from_value(body).unwrap();
        let reply = at_once(self.read(space, &body)).unwrap();
        reply.map(|text| serde_json::from_str(&text).unwrap())
    }

    /// Returns what `message` answers in `space` to the body `body`, which [`PRINCIPAL`] sends and which it answers at once.
    fn message(&self, space: &Space, body: Value) -> Result<MessageReply, NotReplied> {
        at_once(message(
            &self.runs,
            &self.deployments,
            &self.graphs,
            &self.runner,
            space,
            PRINCIPAL,
            serde_json::from_value(body).unwrap(),
        ))
        .unwrap()
    }
}

/// Returns the space `shop`.
#[cfg(test)]
fn shop() -> Space {
    "shop".parse().unwrap()
}

/// Returns the instant that `text` writes.
#[cfg(test)]
fn instant(text: &str) -> Instant {
    text.parse().unwrap()
}

/// What `start`, `read` and `message` give is a future that can be sent to another thread, over ports whose adapters can be shared between threads.
///
/// Scenario: a `start`, a `read` and a `message`, each over the server's adapters, are handed to a function that takes a value that can be sent.
///
/// Expected behavior:
/// - it compiles; and each is dropped unasked.
#[test]
fn what_start_read_and_message_give_can_be_sent_between_threads() {
    fn sent<T: Send>(_: T) {}
    let server = Server::default();
    let body: Start = serde_json::from_value(json!({"workflow": "orders"})).unwrap();
    let asked: Read =
        serde_json::from_value(json!({"run": "r", "after": 1, "wait_seconds": 1})).unwrap();
    let space = shop();
    sent(start(
        &server.runs,
        &server.deployments,
        &server.graphs,
        &server.runner,
        &server.clock,
        &space,
        PRINCIPAL,
        &body,
    ));
    sent(server.read(&space, &asked));
    sent(message(
        &server.runs,
        &server.deployments,
        &server.graphs,
        &server.runner,
        &space,
        PRINCIPAL,
        serde_json::from_value(
            json!({"run": "r", "id": "m-1", "receive": "payment", "payload": null}),
        )
        .unwrap(),
    ));
}
