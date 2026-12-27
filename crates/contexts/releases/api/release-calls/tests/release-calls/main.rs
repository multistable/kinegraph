// SPDX-License-Identifier: Apache-2.0
//! What releases' calls `deploy`, `plan` and `deployment` reply (API §1, §3, §4, §7.2), each test on tokio's runtime of one thread: over releases' tables in SQLite in memory, a deployment made, made again over what is live, refused by each of the two stages, and read back by its number; a plan of each; a body held to the call's definition in its published schema, and what a deployment is given to a value's bound, before its type reads it; their refusals, of what keeps the deployments where it serves nothing, the port's adapter in memory with the fault `Unavailable`, included by its path, and where it cannot read back what it holds, a row planted by SQL. A request that a client sends is judged by access's judge in production mode, over the listed credentials of an admin and of an operator, and answered as a server answers what the judge admits: its body read within the call's own bound and within ten seconds, the one member of the listener's bounds that these tests state over those of `requests`' file of replies, which they include by its path to read each reply and to send each request on a runtime of one thread with a listed credential.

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
mod plans;
#[cfg(test)]
mod read_back;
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
use kinegraph_graphs::Instant;
#[cfg(test)]
use kinegraph_release_calls::{
    DEPLOY, DEPLOYMENT, PLAN, answer_deploy, answer_deployment, answer_plan,
};
#[cfg(test)]
use listen::Bounds;
#[cfg(test)]
use releases_sqlite::{KEEP_DEPLOYMENTS, MAKE_TABLES, Tables};
#[cfg(test)]
use requests::{Calls, Judge};
#[cfg(test)]
use serde_json::{Value, json};
#[cfg(test)]
use sqlite::{forward, memory};

#[cfg(test)]
use crate::replied::{BOUNDS, Replied, gate, judged, on_one_thread, posted, replied, shop};

/// Returns releases' tables in a database in memory, moved by both of releases' moves, in which `planted`, statements of SQL, are first run where they are given.
#[cfg(test)]
fn tables(planted: Option<&str>) -> Tables {
    let mut connection = memory().unwrap();
    forward(&mut connection, &[MAKE_TABLES, KEEP_DEPLOYMENTS]).unwrap();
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

/// The name of the principal that makes the tests' deployments, where the call is answered with no judge.
#[cfg(test)]
const MADE_BY: &str = "listed:admin-shop";

/// Returns the instant at which the tests' deployments are made, where the call is answered with no judge.
#[cfg(test)]
fn made_at() -> Instant {
    "2026-12-27T09:30:00.25Z".parse().unwrap()
}

/// Returns the reply to `deploy` in `shop` with `body`, an object, answered over `kept`, made by [`MADE_BY`] at [`made_at`].
#[cfg(test)]
async fn deployed(kept: &impl KeptDeployments, body: &Value) -> Replied {
    replied(answer_deploy(&shop(), MADE_BY, made_at(), body.as_object().unwrap(), kept).await)
}

/// Returns the reply to `plan` in `shop` with `body`, an object, answered over `kept`.
#[cfg(test)]
async fn planned(kept: &impl KeptDeployments, body: &Value) -> Replied {
    replied(answer_plan(&shop(), body.as_object().unwrap(), kept).await)
}

/// Returns the reply to `deployment` in `shop` with `body`, an object, answered over `kept`.
#[cfg(test)]
async fn read_back(kept: &impl KeptDeployments, body: &Value) -> Replied {
    replied(answer_deployment(&shop(), body.as_object().unwrap(), kept).await)
}

/// A call of releases that a test sends through access's judge.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    /// `deploy`.
    Deploy,
    /// `plan`.
    Plan,
    /// `deployment`.
    Deployment,
}

/// Returns the reply to the request of `body` sent to `deploy` in `shop` with `POST` and the credential of `role`, judged by access's judge in production mode over the call, and answered over `kept` as a server answers what the judge admits.
#[cfg(test)]
async fn sent(kept: &impl KeptDeployments, role: Role, body: Vec<u8>) -> Replied {
    sent_to(Asked::Deploy, kept, role, body).await
}

/// Returns the reply to the request of `body` sent to `asked` in `shop` with `POST` and the credential of `role`, judged by access's judge in production mode over releases' three calls, and answered over `kept` as a server answers what the judge admits: a `deploy` made by the principal that the judge admitted, at [`made_at`].
#[cfg(test)]
async fn sent_to(asked: Asked, kept: &impl KeptDeployments, role: Role, body: Vec<u8>) -> Replied {
    let calls: Calls<Asked, ()> = Calls::new(
        [
            (DEPLOY, Asked::Deploy),
            (PLAN, Asked::Plan),
            (DEPLOYMENT, Asked::Deployment),
        ],
        [],
    );
    let bounds = Bounds {
        body_time: Duration::from_secs(10),
        ..BOUNDS
    };
    let roles = [Role::Admin, Role::Operator, Role::Viewer, Role::Worker];
    let judge = Judge::new(calls, gate(&roles), bounds);
    let call = match asked {
        Asked::Deploy => "deploy",
        Asked::Plan => "plan",
        Asked::Deployment => "deployment",
    };
    let request = posted(&format!("/v1/spaces/shop/releases/{call}"), role, body);
    judged(
        &judge,
        request,
        async |asked, principal, space, body| match asked {
            Asked::Deploy => answer_deploy(&space, principal.name(), made_at(), &body, kept).await,
            Asked::Plan => answer_plan(&space, &body, kept).await,
            Asked::Deployment => answer_deployment(&space, &body, kept).await,
        },
    )
    .await
}

/// What `answer_deploy`, `answer_plan` and `answer_deployment` give is a future that can be sent to another thread, so that the listener, which spawns the answer of each connection as a task, can answer with it.
///
/// Scenario: a `deploy`, a `plan` and a `deployment` over releases' tables are each handed to a function that takes a value that can be sent.
///
/// Expected behavior:
/// - it compiles; and it is dropped unasked.
#[test]
fn what_the_answer_gives_can_be_sent_between_threads() {
    fn sent<T: Send>(_: T) {}
    let (kept, body) = (tables(None), stating(&[document("orders", &json!(1))]));
    sent(answer_deploy(
        &shop(),
        MADE_BY,
        made_at(),
        body.as_object().unwrap(),
        &kept,
    ));
    sent(answer_plan(&shop(), body.as_object().unwrap(), &kept));
    sent(answer_deployment(
        &shop(),
        json!({"number": 1}).as_object().unwrap(),
        &kept,
    ));
}
