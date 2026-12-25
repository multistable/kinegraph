// SPDX-License-Identifier: Apache-2.0
//! What releases' call `deploy` replies (API §1, §3, §4, §7.2), each test on tokio's runtime of one thread: over releases' tables in SQLite in memory, a deployment made, made again over what is live, and refused by each of the two stages; a body held to the call's definition in its published schema before its type reads it; its refusals, of what keeps the deployments where it serves nothing, a port of the tests' own, and where it cannot read back what it holds, a row planted by SQL. A request that a client sends is judged by access's judge in production mode, over the listed credentials of an admin and of an operator, and answered as a server answers what the judge admits: its body read within the call's own bound.

#[cfg(test)]
mod bodies;
#[cfg(test)]
mod deploys;
#[cfg(test)]
mod unanswered;

#[cfg(test)]
use std::future::Future;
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
use kept_deployments::KeptDeployments;
#[cfg(test)]
use kinegraph_release_calls::{DEPLOY, answer_deploy};
#[cfg(test)]
use listen::Bounds;
#[cfg(test)]
use principals::{Gate, Listed, ListedCredential, Mode, Spaces};
#[cfg(test)]
use releases_sqlite::{MAKE_TABLES, Tables};
#[cfg(test)]
use requests::{Admitted, Calls, Judge, Judged, problem};
#[cfg(test)]
use serde_json::{Value, json};
#[cfg(test)]
use sha2::{Digest as _, Sha256};
#[cfg(test)]
use sqlite::{forward, memory};

/// The listener's bounds, within which the judge reads a refused request's body off.
#[cfg(test)]
const BOUNDS: Bounds = Bounds {
    head: 16_384,
    head_time: Duration::from_secs(1),
    body: 4_096,
    body_time: Duration::from_secs(10),
    connections: 1,
    drain_time: Duration::from_secs(1),
};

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

/// Runs `test` to its end on a runtime of one thread with a timer.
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

/// Returns what knows the credentials of a server in production mode, which lists one for `shop` of an admin and one of an operator.
#[cfg(test)]
fn gate() -> Gate {
    let listed = [Role::Admin, Role::Operator].map(|role| ListedCredential {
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

/// Returns the reply to the request of `body` sent to `deploy` in `shop` with `POST` and the credential of `role`, judged by access's judge in production mode over the call, and answered over `kept` as a server answers what the judge admits.
#[cfg(test)]
async fn sent(kept: &impl KeptDeployments, role: Role, body: Vec<u8>) -> Replied {
    let calls: Calls<(), ()> = Calls::new([(DEPLOY, ())], []);
    let judge = Judge::new(calls, gate(), BOUNDS);
    let (head, body) = Request::post("/v1/spaces/shop/releases/deploy")
        .header("authorization", format!("Bearer {}", credential(role)))
        .header("content-type", "application/json")
        .body(Full::<Bytes>::from(body))
        .unwrap()
        .into_parts();
    let reply = match judge.judge(&head, body).await.unwrap() {
        Judged::Refused(refusal) => problem(refusal),
        Judged::Admitted(Admitted::InSpace {
            answered: (),
            principal: _,
            space,
            body,
        }) => answer_deploy(&space, &body, kept).await,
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

/// What `answer_deploy` gives is a future that can be sent to another thread, so that a host serves it on a runtime of many threads.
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
