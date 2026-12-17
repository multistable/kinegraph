// SPDX-License-Identifier: Apache-2.0
//! The routes of a server that the built program runs.

use crate::run;
use crate::running::{PATIENCE, Running, call};

/// Each route gives its status, its type and its body, and the description is the very bytes that the command prints.
///
/// Scenario: a running server is asked for `/`, `/livez`, `/readyz` and `/v1/describe`; the command `describe` is run beside it.
///
/// Expected behavior:
/// - `/` is the embedded index, as HTML;
/// - `/livez` and `/readyz` are answered 200 with an empty body;
/// - `/v1/describe` is the bytes of the command's standard output, as JSON.
#[test]
fn each_route_gives_what_it_is_asked_for() {
    let (_running, address) = Running::ready();
    let index = ui_files::file("index.html").unwrap().bytes.to_vec();
    let described = run(&["describe"]).unwrap().stdout;
    let routes = [
        ("/", "text/html; charset=utf-8", index),
        ("/livez", "", Vec::new()),
        ("/readyz", "", Vec::new()),
        ("/v1/describe", "application/json", described),
    ];
    for (path, media_type, body) in routes {
        let answer = call(address, "GET", path, b"");

        assert_eq!(answer.status, 200, "{path}");
        assert_eq!(answer.header("content-type"), media_type, "{path}");
        assert_eq!(answer.body, body, "{path}");
    }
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

/// A path of no route and a method that a route does not take are refused, and a caller that sent a body reads its refusal.
///
/// Scenario: a running server is sent `GET` on paths that no route has, then `POST` with a body of 60,000 bytes on such a path and on `/v1/describe`.
///
/// Expected behavior:
/// - each call on no route is answered 404, with an empty body;
/// - the `POST` on a route is answered 405, with the methods that it takes.
#[test]
fn what_no_route_takes_is_refused() {
    let (_running, address) = Running::ready();
    let body = vec![b'a'; 60_000];

    for path in ["/v1", "/livez/", "/v1/describe/x", "//index.html"] {
        let answer = call(address, "GET", path, b"");
        assert_eq!((answer.status, answer.body.as_slice()), (404, &b""[..]));
    }
    let unknown = call(address, "POST", "/v1/nothing", &body);
    let refused = call(address, "POST", "/v1/describe", &body);

    assert_eq!(unknown.status, 404);
    assert_eq!(
        (refused.status, refused.header("allow")),
        (405, "get, head")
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
