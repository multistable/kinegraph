// SPDX-License-Identifier: Apache-2.0
//! The calls in a space of a server that the built program runs: runs' `start`, `read` and `message`, the worker's `take`, `beat` and `settle`, and releases' `deploy`, each answered by its route once the judge admitted it, and judged before it is answered; a deployment stamped with the server's clock; and `deploy`'s body, read to its own bound through the program, and read whole where it is refused.
//!
//! Each server is in a folder of the test's own, so its store is its own. A deployment is the thin workflow of the runner port's cases, with the manifest of its refund, which states a `timeout_seconds` of a day.

use std::fs;
use std::path::Path;

use graphs::Instant;
use runner::Clock as _;
use runs_clock::SystemClock;
use serde_json::{Value, json};

use crate::running::{Answer, DEVELOPMENT, Running, declared, posted, take, thin, thin_big};
use crate::settings::LISTED;
use crate::settings::trusting::Trusted;
use crate::shared::folder;
use crate::starting::migrated_in;
use crate::walked::IN_SPACE;

/// The most bytes that `deploy`'s body may hold (API §1).
const SIXTEEN_MIB: usize = 16_777_216;

/// A body past 2 MiB, every call's bound but `deploy`'s, and within `deploy`'s.
const THREE_MIB: usize = 3_145_728;

/// The tests' credential of a viewer in `shop`.
const VIEWER: &str = "the-hosts-tests-viewer-credential-in-shop_0123";

/// The tests' credential of a worker in `shop`.
const WORKER: &str = "the-hosts-tests-worker-credential-in-shop_0123";

/// The settings of a server in production that keeps a SQLite store in `production.db` and lists three credentials by their SHA-256: `production.toml`'s, the tests' listed credential, [`LISTED`], as an operator in `north`, and after it [`VIEWER`]'s and [`WORKER`]'s in `shop`.
const LISTING: &str = concat!(
    include_str!("production.toml"),
    r#"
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
"#
);

/// Returns the body of a deployment of the thin workflow, with the manifest of its refund that the runner port's cases hold.
fn thin_deployment() -> Value {
    let manifests: Vec<Value> = (thin_big().manifests.iter())
        .map(|text| serde_json::from_str(text).unwrap())
        .collect();
    json!({"workflows": [{"document": thin(&json!({}))}], "manifests": manifests})
}

/// Returns each call in a space that the tests walk, [`IN_SPACE`], by its context and its name, with a body that the call takes.
fn each_call() -> Vec<(&'static str, Value)> {
    IN_SPACE.iter().map(|&call| (call, body_of(call))).collect()
}

/// Returns a body that `call`, a context and its call's name, takes: a `start` of a workflow that is not deployed, a `read` of a run that is not there, a `message` to one, a `take` that waits for nothing, a `beat` and a `settle` of an attempt that was never handed out, a `deploy` and a `plan` of the thin workflow, and a `deployment` of the number 1.
///
/// # Panics
///
/// Where `call` is none of those: a call added to the program's table is given its body here.
fn body_of(call: &str) -> Value {
    let never = json!({"protocol": 1, "key": "[\"elsewhere\"]", "attempt": 1});
    match call {
        "runs/start" => json!({"workflow": "orders"}),
        "runs/read" => json!({"run": "never-started"}),
        "runs/message" => {
            json!({"run": "never-started", "id": "m-1", "receive": "paid", "payload": null})
        }
        "runs/take" => take(0),
        "runs/beat" => never,
        "runs/settle" => {
            let mut settled = never;
            settled["result"] = json!({"refund_id": "r1"});
            settled
        }
        "releases/deploy" | "releases/plan" => thin_deployment(),
        "releases/deployment" => json!({"number": 1}),
        _ => panic!("the tests give no body for `{call}`"),
    }
}

/// Returns the status and the reason of `answer`, the reason empty where it is no problem.
fn judged(answer: &Answer) -> (u16, String) {
    (answer.status, answer.reason())
}

/// Each call in a space is answered by its route: none is `unknown_route`, and each answers what its use case gives.
///
/// Scenario: a server in development is asked, in `shop`, as the development identity: `start` of a workflow that is not deployed; `read` of a run that is not there, and `message` to one; `take` of `shop.refund@1`, which waits for nothing; `beat` and `settle` of an attempt that was never handed out; `deploy` of the thin workflow; `plan` of it again; and `deployment` of the number 1.
///
/// Expected behavior:
/// - `deploy` is 200 with the deployment's number, 1;
/// - `plan` is 200 with no change, and `deployment` 200 with the deployment numbered 1, made by `dev`;
/// - `start` is 422 `start_refused`, and `read` and `message` 404 `not_found`;
/// - `take` is 200 with no job;
/// - `beat` and `settle` are 200 `unknown`.
#[test]
fn each_call_in_a_space_is_answered_by_its_route() {
    let (_running, address) = Running::ready_in(&folder("in-space-routes"), &DEVELOPMENT);
    let answers: Vec<_> = (each_call().into_iter())
        .map(|(call, body)| posted(address, call, "", body.to_string().as_bytes()))
        .collect();
    let [
        start,
        read,
        message,
        take,
        beat,
        settle,
        deploy,
        plan,
        deployment,
    ]: [Answer; 9] = answers.try_into().unwrap();

    assert_eq!((deploy.status, &deploy.json()["number"]), (200, &json!(1)));
    assert_eq!((plan.status, plan.json()), (200, json!({"changes": []})));
    let read_back = deployment.json();
    assert_eq!(
        (
            deployment.status,
            &read_back["number"],
            &read_back["made_by"]
        ),
        (200, &json!(1), &json!("dev"))
    );
    assert_eq!(judged(&start), (422, "start_refused".to_owned()));
    for answer in [read, message] {
        assert_eq!(judged(&answer), (404, "not_found".to_owned()));
    }
    assert_eq!((take.status, take.json()), (200, json!({"jobs": []})));
    for answer in [beat, settle] {
        assert_eq!(
            (answer.status, answer.json()),
            (200, json!({"verdict": "unknown"}))
        );
    }
}

/// The server stamps a deployment with its clock, read as it takes the request: the instant that the deployment is read back with lies between a reading of the clock before the request and one after its answer.
///
/// Scenario: in a server in development, the clock is read; `deploy` of the thin workflow is asked in `shop`; the clock is read again; and the deployment is read back by the number that `deploy` answered.
///
/// Expected behavior:
/// - `deploy` is 200 with the number 1, and `deployment` of it is 200;
/// - its `made_at` is no earlier than the first reading and no later than the second.
#[test]
fn a_deployment_is_stamped_with_the_server_s_clock_as_it_is_taken() {
    let (_running, address) = Running::ready_in(&folder("in-space-clock"), &DEVELOPMENT);

    let before = SystemClock.now();
    let deploy = posted(
        address,
        "releases/deploy",
        "",
        thin_deployment().to_string().as_bytes(),
    );
    let after = SystemClock.now();
    let number = &deploy.json()["number"];
    let body = json!({"number": number}).to_string();
    let deployment = posted(address, "releases/deployment", "", body.as_bytes());
    let read_back = deployment.json();
    let made_at: Instant = read_back["made_at"].as_str().unwrap().parse().unwrap();

    assert_eq!(
        (deploy.status, number, deployment.status),
        (200, &json!(1), 200)
    );
    assert!(
        before <= made_at && made_at <= after,
        "{before} {made_at} {after}"
    );
}

/// Each call in a space is judged before it is answered (API §3): a caller with no credential is `unauthenticated`, a credential for another space finds no space, and each call needs its permission.
///
/// Scenario: a server in production over the store that `migrate` made lists a viewer and a worker in `shop`, and an operator in `north`, and trusts an identity provider, which signed a credential for each of the same three; each call in a space is asked in `shop` with no credential, and with each of the six.
///
/// Expected behavior:
/// - with no credential, each is 401 `unauthenticated`;
/// - with the operator in `north`, listed or signed, each is 404 `not_found`;
/// - with each viewer, each but `read`, `plan` and `deployment` is 403 `forbidden`, and those are answered by their routes: `read` 404 `not_found`, the run not being there, `plan` 200, and `deployment` 404 `not_found`, no deployment being there;
/// - with each worker, `start`, `read`, `message`, `deploy`, `plan` and `deployment` are 403 `forbidden`, and `take`, `beat` and `settle` are 200.
#[test]
fn each_call_in_a_space_is_judged_before_it_is_answered() {
    let at = folder("in-space-judged");
    let trusted = Trusted::new();
    let settings = listing(&at, &trusted);
    assert!(migrated_in(&at, &["--config", &settings]).status.success());
    let (_running, address) =
        Running::ready_in(&at, &["--config", &settings, "--listen", "127.0.0.1:0"]);
    let bearer = |credential: &str| format!("authorization: Bearer {credential}\r\n");
    let asked = |headers: &str| {
        (each_call().into_iter())
            .map(|(call, body)| {
                judged(&posted(address, call, headers, body.to_string().as_bytes()))
            })
            .collect::<Vec<_>>()
    };
    let (unauthenticated, not_found, forbidden, ok) = (
        (401, "unauthenticated".to_owned()),
        (404, "not_found".to_owned()),
        (403, "forbidden".to_owned()),
        (200, String::new()),
    );

    assert_eq!(asked(""), [0; 9].map(|_| unauthenticated.clone()));
    let signed = |role, space| trusted.credential(role, space);
    for elsewhere in [LISTED, &signed("operator", "north")] {
        assert_eq!(asked(&bearer(elsewhere)), [0; 9].map(|_| not_found.clone()));
    }
    for viewer in [VIEWER, &signed("viewer", "shop")] {
        assert_eq!(
            asked(&bearer(viewer)),
            [
                &forbidden, &not_found, &forbidden, &forbidden, &forbidden, &forbidden, &forbidden,
                &ok, &not_found,
            ]
            .map(Clone::clone)
        );
    }
    for worker in [WORKER, &signed("worker", "shop")] {
        assert_eq!(
            asked(&bearer(worker)),
            [
                &forbidden, &forbidden, &forbidden, &ok, &ok, &ok, &forbidden, &forbidden,
                &forbidden,
            ]
            .map(Clone::clone)
        );
    }
}

/// Writes [`LISTING`], with the table of the identity provider `trusted` after it, in the folder `at`, and returns the file's path.
fn listing(at: &Path, trusted: &Trusted) -> String {
    let path = at.join("listing.toml");
    fs::write(&path, format!("{LISTING}{}", trusted.table())).unwrap();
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

/// A refused `deploy` past every other call's bound is read whole and answered, not reset: what the listener reads off a refused request is the most that any call takes, `deploy`'s (API §1, §3).
///
/// Scenario: a server in development is sent, in `shop`, a `deploy` of 3,145,728 bytes that names the media type `text/plain`, its body sent whole.
///
/// Expected behavior:
/// - it is answered 415 `unsupported_media_type`, and the answer is read whole.
#[test]
fn a_refused_deployment_past_two_mib_is_read_whole_and_answered() {
    let (_running, address) = Running::ready_in(&folder("in-space-refused"), &DEVELOPMENT);
    let mut padded = thin_deployment().to_string().into_bytes();
    padded.resize(THREE_MIB, b' ');

    let refused = posted(
        address,
        "releases/deploy",
        "content-type: text/plain\r\n",
        &padded,
    );

    assert_eq!(judged(&refused), (415, "unsupported_media_type".to_owned()));
}
