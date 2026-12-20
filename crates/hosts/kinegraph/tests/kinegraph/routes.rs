// SPDX-License-Identifier: Apache-2.0
//! The routes of a server that the built program runs: those that ask no credential, and those that the judge judges.

use serde_json::{Value, json};

use crate::run;
use crate::running::{PATIENCE, Running, call, sent};

/// The reasons, as the repository commits them.
const REASONS: &str = include_str!("../../../../../contracts/reasons.json");

/// The committed schema of the answer of `whoami`.
const WHOAMI: &str = include_str!("../../../../../contracts/schemas/whoami.v1.json");

/// Each route that asks no credential gives its status, its type and its body; the description is the very bytes that the command prints, and the reasons are those that the repository commits.
///
/// Scenario: a running server is asked for `/`, `/livez`, `/readyz`, `/v1/describe`, `/v1/reasons` and `/v1/reasons/forbidden`; the command `describe` is run beside it.
///
/// Expected behavior:
/// - `/` is the embedded index, as HTML;
/// - `/livez` and `/readyz` are answered 200 with an empty object;
/// - `/v1/describe` is the bytes of the command's standard output, as JSON;
/// - `/v1/reasons` is the committed list, and `/v1/reasons/forbidden` its item for `forbidden`.
#[test]
fn each_route_gives_what_it_is_asked_for() {
    let (_running, address) = Running::ready();
    let index = ui_files::file("index.html").unwrap().bytes.to_vec();
    let described = run(&["describe"]).unwrap().stdout;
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

/// `HEAD` is answered as `GET` is, with no body.
///
/// Scenario: a running server is asked for `/v1/describe` with `GET`, and then with `HEAD`.
///
/// Expected behavior:
/// - both are answered 200, and give the same type and the same length;
/// - the second has no body.
#[test]
fn head_is_answered_with_no_body() {
    let (_running, address) = Running::ready();

    let [get, head] = ["GET", "HEAD"].map(|method| call(address, method, "/v1/describe", b""));

    assert_eq!((get.status, head.status), (200, 200));
    for name in ["content-type", "content-length"] {
        assert_eq!(get.header(name), head.header(name), "{name}");
        assert_ne!(head.header(name), "", "{name}");
    }
    assert_eq!(head.body, b"");
}

/// Every request but those of the open routes is judged, and one that names no call is `unknown_route`, as a problem, which a caller that sent a body reads; a reason that is not one is `not_found`.
///
/// Scenario: a running server in development mode is sent `GET` on paths that no route has, then `POST` with a body of 2,097,152 bytes, the most that a call takes, on such a path and on `/v1/describe`, then `GET` on `/v1/reasons/nothing`.
///
/// Expected behavior:
/// - each call on no route, and the `POST` on an open route, is answered 404 `unknown_route`;
/// - the reason that is not one is answered 404 `not_found`.
#[test]
fn what_no_route_takes_is_refused() {
    let (_running, address) = Running::ready();
    let body = vec![b'a'; 2_097_152];

    for path in ["/v1", "/livez/", "/v1/describe/x", "//index.html"] {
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
    let nothing = call(address, "GET", "/v1/reasons/nothing", b"");
    assert_eq!(
        (nothing.status, nothing.reason()),
        (404, "not_found".to_owned())
    );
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

/// An address that another program listens on is refused with what to do.
///
/// Scenario: a second server is started on the address of a running one.
///
/// Expected behavior:
/// - it writes nothing to standard output, and exits 1;
/// - standard error is one line, which names the address and `--listen`.
#[test]
fn an_address_that_is_taken_is_refused_with_what_to_do() {
    let (_running, address) = Running::ready();

    let mut second = Running::start(&["--listen", &address.to_string()]);
    let ended = second.ended(PATIENCE).unwrap();

    let said = format!(
        "kinegraph: another program listens on {address}: stop it, or give another address with `--listen <address>:<port>`\n"
    );
    assert_eq!(ended.code(), Some(1));
    assert_eq!(second.rest(), (Vec::new(), said));
}
