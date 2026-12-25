// SPDX-License-Identifier: Apache-2.0
//! The calls in a space of a server that the built program runs: runs' `start` and `read`, the worker's `take`, `beat` and `settle`, and releases' `deploy`, each answered by its route once the judge admitted it, and judged before it is answered; and `deploy`'s body, read to its own bound through the program.
//!
//! Each server is in a folder of the test's own, so its store is its own. A deployment is the thin workflow of the runner port's cases, with the manifest of its refund, which states a `timeout_seconds` of a day.

use std::fs;
use std::net::SocketAddr;
use std::path::Path;

use runner::cases;
use serde_json::{Value, json};

use crate::running::{Answer, Running, declared, sent};
use crate::settings::LISTED;
use crate::shared::folder;
use crate::starting::migrated_in;

/// The words of a start in development on a port of `127.0.0.1` that the system chooses.
pub(crate) const DEVELOPMENT: [&str; 2] = ["--listen", "127.0.0.1:0"];

/// The `timeout_seconds` that the tests' thin workflow states on its `refund`: a day, so that no limit of an attempt that no worker is handed comes before a test ends.
const A_DAY: u32 = 86_400;

/// The most bytes that `deploy`'s body may hold (API §1).
const SIXTEEN_MIB: usize = 16_777_216;

/// The tests' credential of a viewer in `shop`.
const VIEWER: &str = "the-hosts-tests-viewer-credential-in-shop_0123";

/// The tests' credential of a worker in `shop`.
const WORKER: &str = "the-hosts-tests-worker-credential-in-shop_0123";

/// The settings of a server in production that keeps a SQLite store in `production.db` and lists three credentials by their SHA-256: [`VIEWER`]'s and [`WORKER`]'s in `shop`, and the tests' listed credential, [`LISTED`], as an operator in `north`.
const LISTING: &str = r#"mode = "production"

[store]
kind = "sqlite"
data = "production.db"

[[access.credentials]]
name = "viewer"
role = "viewer"
space = "shop"
sha256 = "281d5023f98c46fa5a6319cc4e9a87464cef86d0c699824f8e818a7081ac0b1b"

[[access.credentials]]
name = "worker"
role = "worker"
space = "shop"
sha256 = "782c61d269917063abcee3bcb63384de4260f4ee98e9d9fa6566151b659de21d"

[[access.credentials]]
name = "ci"
role = "operator"
space = "north"
sha256 = "02327a1cf70ce8cdad8bfe205e275d0e8970460b5f4ac8c50c1e2c77734755cc"
"#;

/// Returns the document of the runner port's thin workflow, its `refund` stating a `timeout_seconds` of [`A_DAY`], with each member of `with` given to the refund's own.
pub(crate) fn thin(with: &Value) -> Value {
    let case = (cases().into_iter())
        .find(|case| case.name == "thin_big")
        .unwrap();
    let mut document: Value = serde_json::from_str(case.document).unwrap();
    let nodes = document["nodes"].as_array_mut().unwrap();
    let refund = (nodes.iter_mut())
        .find(|node| node["id"] == "refund")
        .unwrap();
    refund["timeout_seconds"] = json!(A_DAY);
    for (member, value) in with.as_object().unwrap() {
        refund["with"][member] = value.clone();
    }
    document
}

/// Returns the body of a deployment of the thin workflow, with the manifest of its refund that the runner port's cases hold.
fn thin_deployment() -> Value {
    let case = (cases().into_iter())
        .find(|case| case.name == "thin_big")
        .unwrap();
    let manifests: Vec<Value> = (case.manifests.iter())
        .map(|text| serde_json::from_str(text).unwrap())
        .collect();
    json!({"workflows": [{"document": thin(&json!({}))}], "manifests": manifests})
}

/// Returns the answer of the server at `address` to `call`, a context and its call's name, in `shop`, with the header lines `headers` and the body `body`.
pub(crate) fn posted(address: SocketAddr, call: &str, headers: &str, body: &[u8]) -> Answer {
    sent(
        address,
        &format!("POST /v1/spaces/shop/{call}"),
        headers,
        body,
    )
}

/// Returns the body of a worker's `take` of `shop.refund@1`, of one job, which waits for nothing.
fn take() -> Value {
    json!({
        "protocol": 1,
        "name": "refunds-1",
        "build": "4fc4313",
        "kinds": ["shop.refund@1"],
        "max_jobs": 1,
        "wait_seconds": 0,
    })
}

/// Returns each call in a space, by its context and its name, with a body that the call takes.
fn each_call() -> [(&'static str, Value); 6] {
    let never = json!({"protocol": 1, "key": "[\"elsewhere\"]", "attempt": 1});
    let mut settled = never.clone();
    settled["result"] = json!({"refund_id": "r1"});
    [
        ("runs/start", json!({"workflow": "orders"})),
        ("runs/read", json!({"run": "never-started"})),
        ("runs/take", take()),
        ("runs/beat", never),
        ("runs/settle", settled),
        ("releases/deploy", thin_deployment()),
    ]
}

/// Returns the status and the reason of `answer`, the reason empty where it is no problem.
fn judged(answer: &Answer) -> (u16, String) {
    (answer.status, answer.reason())
}

/// Each call in a space is answered by its route: none is `unknown_route`, and each answers what its use case gives.
///
/// Scenario: a server in development is asked, in `shop`, as the development identity: `deploy` of the thin workflow; `start` of a workflow that is not deployed; `read` of a run that is not there; `take` of `shop.refund@1`, which waits for nothing; and `beat` and `settle` of an attempt that was never handed out.
///
/// Expected behavior:
/// - `deploy` is 200 with the deployment's number, 1;
/// - `start` is 422 `start_refused`, and `read` 404 `not_found`;
/// - `take` is 200 with no job;
/// - `beat` and `settle` are 200 `unknown`.
#[test]
fn each_call_in_a_space_is_answered_by_its_route() {
    let (_running, address) = Running::ready_in(&folder("in-space-routes"), &DEVELOPMENT);
    let answers =
        each_call().map(|(call, body)| posted(address, call, "", body.to_string().as_bytes()));
    let [start, read, take, beat, settle, deploy] = answers;

    assert_eq!((deploy.status, &deploy.json()["number"]), (200, &json!(1)));
    assert_eq!(judged(&start), (422, "start_refused".to_owned()));
    assert_eq!(judged(&read), (404, "not_found".to_owned()));
    assert_eq!((take.status, take.json()), (200, json!({"jobs": []})));
    for answer in [beat, settle] {
        assert_eq!(
            (answer.status, answer.json()),
            (200, json!({"verdict": "unknown"}))
        );
    }
}

/// Each call in a space is judged before it is answered (API §3): a caller with no credential is `unauthenticated`, a credential for another space finds no space, and each call needs its permission.
///
/// Scenario: a server in production over the store that `migrate` made lists a viewer and a worker in `shop`, and an operator in `north`; each call in a space is asked in `shop` with no credential, and with each of the three.
///
/// Expected behavior:
/// - with no credential, each is 401 `unauthenticated`;
/// - with the operator in `north`, each is 404 `not_found`;
/// - with the viewer, each but `read` is 403 `forbidden`, and `read` is answered by its route: 404 `not_found`, the run not being there;
/// - with the worker, `start`, `read` and `deploy` are 403 `forbidden`, and `take`, `beat` and `settle` are 200.
#[test]
fn each_call_in_a_space_is_judged_before_it_is_answered() {
    let at = folder("in-space-judged");
    let settings = listing(&at);
    assert!(migrated_in(&at, &["--config", &settings]).status.success());
    let (_running, address) =
        Running::ready_in(&at, &["--config", &settings, "--listen", "127.0.0.1:0"]);
    let bearer = |credential: &str| format!("authorization: Bearer {credential}\r\n");
    let asked = |headers: &str| {
        each_call().map(|(call, body)| {
            judged(&posted(address, call, headers, body.to_string().as_bytes()))
        })
    };
    let (unauthenticated, not_found, forbidden, ok) = (
        (401, "unauthenticated".to_owned()),
        (404, "not_found".to_owned()),
        (403, "forbidden".to_owned()),
        (200, String::new()),
    );

    assert_eq!(asked(""), [0; 6].map(|_| unauthenticated.clone()));
    assert_eq!(asked(&bearer(LISTED)), [0; 6].map(|_| not_found.clone()));
    assert_eq!(
        asked(&bearer(VIEWER)),
        [
            &forbidden, &not_found, &forbidden, &forbidden, &forbidden, &forbidden
        ]
        .map(Clone::clone)
    );
    assert_eq!(
        asked(&bearer(WORKER)),
        [&forbidden, &forbidden, &ok, &ok, &ok, &forbidden].map(Clone::clone)
    );
}

/// Writes [`LISTING`] in the folder `at`, and returns the file's path.
fn listing(at: &Path) -> String {
    let path = at.join("listing.toml");
    fs::write(&path, LISTING).unwrap();
    path.display().to_string()
}

/// `deploy`'s body is read to 16 MiB through the program, its call's own bound, past every other call's: a body of 16,777,216 bytes reaches the deployment, and one byte more is `too_large`.
///
/// Scenario: a server in development is sent, in `shop`, a `deploy` whose head declares 16,777,217 bytes, none of which is sent, since a body that declares more than its bound is not read; then `deploy` of the thin workflow padded with spaces to 16,777,216 bytes.
///
/// Expected behavior:
/// - the first is 413 `too_large`;
/// - the second is 200, with the deployment's number, 1.
#[test]
fn a_deployment_body_is_read_to_sixteen_mib_through_the_program() {
    let (_running, address) = Running::ready_in(&folder("in-space-sixteen"), &DEVELOPMENT);
    let mut padded = thin_deployment().to_string().into_bytes();
    padded.resize(SIXTEEN_MIB, b' ');

    let past = declared(
        address,
        "POST /v1/spaces/shop/releases/deploy",
        SIXTEEN_MIB + 1,
    );
    let most = posted(address, "releases/deploy", "", &padded);

    assert_eq!(judged(&past), (413, "too_large".to_owned()));
    assert_eq!((most.status, &most.json()["number"]), (200, &json!(1)));
}
