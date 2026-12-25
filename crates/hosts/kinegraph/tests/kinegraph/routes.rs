// SPDX-License-Identifier: Apache-2.0
//! The routes of a server that the built program runs: those that ask no credential, and those that the judge judges.

use output::{ListenRefused, ListenWhy, ProgramRefusal};
use serde_json::{Value, json};

use crate::lines::{parts, said};
use crate::run;
use crate::running::{PATIENCE, Running, call, sent};

/// The reasons, as the repository commits them.
const REASONS: &str = include_str!("../../../../../contracts/reasons.json");

/// The committed schema of the answer of `whoami`.
const WHOAMI: &str = include_str!("../../../../../contracts/schemas/whoami.v1.json");

/// Each route that asks no credential gives its status, its type and its body; the description is the very bytes that `describe` prints under `program`, and the reasons are those that the repository commits.
///
/// Scenario: a running server is asked for `/`, `/livez`, `/readyz`, `/v1/describe`, `/v1/reasons` and `/v1/reasons/forbidden`; the leaf `describe` is run beside it.
///
/// Expected behavior:
/// - `/` is the embedded index, as HTML;
/// - `/livez` and `/readyz` are answered 200 with an empty object;
/// - `/v1/describe` is the bytes of the program's description in the line of `describe`, ended by one line feed, as JSON;
/// - `/v1/reasons` is the committed list, and `/v1/reasons/forbidden` its item for `forbidden`.
#[test]
fn each_route_gives_what_it_is_asked_for() {
    let (_running, address) = Running::ready();
    let index = ui_files::file("index.html").unwrap().bytes.to_vec();
    let line: Value = serde_json::from_slice(&run(&["describe"]).unwrap().stdout).unwrap();
    let described =
        (serde_json::to_string(&line["result"]["program"]).unwrap() + "\n").into_bytes();
    let routes = [
        ("/", "text/html; charset=utf-8", index),
        ("/livez", "application/json", b"{}".to_vec()),
        ("/readyz", "application/json", b"{}".to_vec()),
        ("/v1/describe", "application/json", described),
    ];
    for (path, media_type, body) in routes {
        let answer = call(address, "GET", path, b"");

        assert_eq!(answer.status, 200, "{path}");
        assert_eq!(answer.header("content-type"), media_type, "{path}");
        assert_eq!(answer.body, body, "{path}");
    }

    let reasons: Value = serde_json::from_str(REASONS).unwrap();
    let listed = call(address, "GET", "/v1/reasons", b"");
    let forbidden = call(address, "GET", "/v1/reasons/forbidden", b"");
    assert_eq!(
        serde_json::from_slice::<Value>(&listed.body).unwrap(),
        reasons
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&forbidden.body).unwrap(),
        reasons["items"][6]
    );
    assert_eq!(reasons["items"][6]["reason"], "forbidden");
}

/// `HEAD` names no call, on an open route too: it is judged, and answered `unknown_route` with no body, as the listener sends no body for it.
///
/// Scenario: a running server in development mode is asked for `/v1/describe` with `HEAD`.
///
/// Expected behavior:
/// - it is answered 404, as a problem, with no body.
#[test]
fn head_names_no_call() {
    let (_running, address) = Running::ready();

    let head = call(address, "HEAD", "/v1/describe", b"");

    assert_eq!(head.status, 404);
    assert_eq!(head.header("content-type"), "application/problem+json");
    assert_eq!(head.body, b"");
}

/// Every request but those of the open routes is judged, and one that names no call is `unknown_route`, as a problem, which a caller that sent a body reads; an address under `/v1/reasons/` that names no reason names no call either.
///
/// Scenario: a running server in development mode is sent `GET` on paths that no route has, then `POST` with a body of 2,097,152 bytes, the most that every call but `deploy` takes, on such a path and on `/v1/describe`.
///
/// Expected behavior:
/// - each call on no route, `/v1/reasons/nothing` among them, and the `POST` on an open route, is answered 404 `unknown_route`.
#[test]
fn what_no_route_takes_is_refused() {
    let (_running, address) = Running::ready();
    let body = vec![b'a'; 2_097_152];

    for path in [
        "/v1",
        "/livez/",
        "/v1/describe/x",
        "//index.html",
        "/v1/reasons/nothing",
    ] {
        let answer = call(address, "GET", path, b"");
        assert_eq!(
            (answer.status, answer.reason()),
            (404, "unknown_route".to_owned()),
            "{path}"
        );
    }
    for path in ["/v1/nothing", "/v1/describe"] {
        let answer = call(address, "POST", path, &body);
        assert_eq!(
            (answer.status, answer.reason()),
            (404, "unknown_route".to_owned()),
            "{path}"
        );
    }
}

/// A server in development mode answers `whoami` as the development identity to a caller with no credential and no page, or its own page, and refuses one from another page.
///
/// Scenario: a running server is asked `POST /v1/access/whoami` with no header, from its own origin, and from another; then with a body that holds a member.
///
/// Expected behavior:
/// - the first two are `dev`, in every space, and in no space by name, as nothing is deployed; the answer meets the committed schema;
/// - the third is 403 `foreign_origin`;
/// - the last is 400 `malformed`.
#[test]
fn whoami_answers_dev_from_the_servers_own_origin_alone() {
    let (_running, address) = Running::ready();
    let own = format!("origin: http://127.0.0.1:{}\r\n", address.port());
    let whoami =
        |headers: &str, body: &[u8]| sent(address, "POST /v1/access/whoami", headers, body);
    let validator = jsonschema::validator_for(&serde_json::from_str(WHOAMI).unwrap()).unwrap();

    for answer in [whoami("", b""), whoami(&own, b"{}")] {
        let answered: Value = serde_json::from_slice(&answer.body).unwrap();
        assert_eq!(answer.status, 200);
        assert_eq!(
            answered,
            json!({"principal": "dev", "spaces": [], "every_space": "dev"})
        );
        assert!(validator.is_valid(&answered));
    }

    let foreign = whoami("origin: https://elsewhere.example\r\n", b"");
    assert_eq!(
        (foreign.status, foreign.reason()),
        (403, "foreign_origin".to_owned())
    );
    let member = whoami("", br#"{"space":"north"}"#);
    assert_eq!(
        (member.status, member.reason()),
        (400, "malformed".to_owned())
    );
}

/// An address that another program listens on is refused as `listen_refused`, `in_use`, with what to do, and the start exits with its class (command line §5).
///
/// Scenario: a second server is started on the address of a running one.
///
/// Expected behavior:
/// - it writes nothing to standard error, and exits 4, `refused`;
/// - standard output is the line of the refusal `listen_refused` of that address, with `in_use`, followed by the descriptions of `serve` and of the program.
#[test]
fn an_address_that_is_taken_is_refused_with_what_to_do() {
    let (_running, address) = Running::ready();

    let mut second = Running::start(&["--listen", &address.to_string()]);
    let ended = second.ended(PATIENCE).unwrap();

    let refusal = ProgramRefusal::ListenRefused(ListenRefused {
        listen: address.to_string(),
        why: ListenWhy::InUse,
    });
    assert_eq!(ended.code(), Some(4));
    let (lines, errors) = second.rest();
    let lines: Vec<_> = lines.iter().map(|line| parts(line)).collect();
    assert_eq!(
        (lines, errors),
        (vec![said("serve", &refusal)], String::new())
    );
}
