// SPDX-License-Identifier: Apache-2.0
//! What releases' call `deploy` replies (API §1, §3, §4, §7.2), each test on tokio's runtime of one thread: over releases' tables in SQLite in memory, a deployment made, made again over what is live, and refused by each of the two stages; a body held to the call's definition in its published schema before its type reads it; its refusals, of what keeps the deployments where it serves nothing, the port's adapter in memory with the fault `Unavailable`, included by its path, and where it cannot read back what it holds, a row planted by SQL. A request that a client sends is judged by access's judge in production mode, over the listed credentials of an admin and of an operator, and answered as a server answers what the judge admits: its body read within the call's own bound and within ten seconds, the one member of the listener's bounds that these tests state over those of `requests`' file of replies, which they include by its path to read each reply and to send each request on a runtime of one thread with a listed credential.

extern crate access as kinegraph_access;
extern crate deployments as kinegraph_deployments;
extern crate graphs as kinegraph_graphs;
extern crate kept_deployments as kinegraph_kept_deployments;
extern crate releases as kinegraph_releases;

#[cfg(test)]
mod bodies;
#[cfg(test)]
mod deploys;
#[cfg(test)]
#[path = "../../../../ports/kept-deployments/tests/kept-deployments/keeping.rs"]
#[expect(
    dead_code,
    reason = "these tests keep nothing through the adapter's `deploy`, and plant no fault of its but `Unavailable`"
)]
mod keeping;
#[cfg(test)]
#[path = "../../../../../access/api/requests/tests/requests/replied.rs"]
mod replied;
#[cfg(test)]
mod unanswered;

#[cfg(test)]
use std::time::Duration;

#[cfg(test)]
use access::Role;
#[cfg(test)]
use kept_deployments::KeptDeployments;
#[cfg(test)]
use kinegraph_release_calls::{DEPLOY, answer_deploy};
#[cfg(test)]
use listen::Bounds;
#[cfg(test)]
use releases_sqlite::{MAKE_TABLES, Tables};
#[cfg(test)]
use requests::{Calls, Judge};
#[cfg(test)]
use serde_json::{Value, json};
#[cfg(test)]
use sqlite::{forward, memory};

#[cfg(test)]
use crate::replied::{BOUNDS, Replied, gate, judged, on_one_thread, posted, replied, shop};

/// Returns releases' tables in a database in memory, in which `planted`, statements of SQL, are first run where they are given.
#[cfg(test)]
fn tables(planted: Option<&str>) -> Tables {
    let mut connection = memory().unwrap();
    forward(&mut connection, &[MAKE_TABLES]).unwrap();
    if let Some(planted) = planted {
        connection.execute_batch(planted).unwrap();
    }
    Tables::new(connection)
}

/// Returns the document of the workflow `name`: a start, then a transform `make` that gives `value`, which needs no manifest.
#[cfg(test)]
fn document(name: &str, value: &Value) -> Value {
    json!({
        "kinegraph": 1,
        "name": name,
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "make", "kind": "transform@1", "with": {"value": value}}
        ],
        "edges": [{"from": "start", "to": "make"}]
    })
}

/// Returns the body of `deploy` that states each of `documents` by its document, and gives no manifest.
#[cfg(test)]
fn stating(documents: &[Value]) -> Value {
    let workflows: Vec<Value> = (documents.iter())
        .map(|document| json!({"document": document}))
        .collect();
    json!({"workflows": workflows})
}

/// Returns the reply to `deploy` in `shop` with `body`, an object, answered over `kept`.
#[cfg(test)]
async fn deployed(kept: &impl KeptDeployments, body: &Value) -> Replied {
    replied(answer_deploy(&shop(), body.as_object().unwrap(), kept).await)
}

/// Returns the reply to the request of `body` sent to `deploy` in `shop` with `POST` and the credential of `role`, judged by access's judge in production mode over the call, and answered over `kept` as a server answers what the judge admits.
#[cfg(test)]
async fn sent(kept: &impl KeptDeployments, role: Role, body: Vec<u8>) -> Replied {
    let calls: Calls<(), ()> = Calls::new([(DEPLOY, ())], []);
    let bounds = Bounds {
        body_time: Duration::from_secs(10),
        ..BOUNDS
    };
    let judge = Judge::new(calls, gate(&[Role::Admin, Role::Operator]), bounds);
    let request = posted("/v1/spaces/shop/releases/deploy", role, body);
    judged(&judge, request, async |(), _, space, body| {
        answer_deploy(&space, &body, kept).await
    })
    .await
}

/// What `answer_deploy` gives is a future that can be sent to another thread, so that the listener, which spawns the answer of each connection as a task, can answer with it.
///
/// Scenario: a `deploy` over releases' tables is handed to a function that takes a value that can be sent.
///
/// Expected behavior:
/// - it compiles; and it is dropped unasked.
#[test]
fn what_the_answer_gives_can_be_sent_between_threads() {
    fn sent<T: Send>(_: T) {}
    let (kept, body) = (tables(None), stating(&[document("orders", &json!(1))]));
    sent(answer_deploy(&shop(), body.as_object().unwrap(), &kept));
}
