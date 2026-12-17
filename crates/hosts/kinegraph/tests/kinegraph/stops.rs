// SPDX-License-Identifier: Apache-2.0
//! How a server that the built program runs stops: at once on Ctrl-C, and after a drain on `SIGTERM`.

use std::io::Read as _;
use std::net::TcpStream;
use std::time::Duration;

use crate::running::{PATIENCE, Running, call, opened};

/// A server stopped by Ctrl-C ends at once, and drops a call in the middle.
///
/// Scenario: a caller sends half a head to a running server, which is then sent `SIGINT`.
///
/// Expected behavior:
/// - the program ends with 0 within 4 s, sooner than a drain would;
/// - the caller's connection is closed with no answer;
/// - the program wrote no more than its first line.
#[test]
fn an_interrupted_server_ends_at_once() {
    let (mut running, address) = Running::ready();
    let mut half = opened(address, b"GET / HTTP/1.1\r\nhost: he");
    // Once a later call is answered, the server holds the half of this one.
    assert_eq!(call(address, "GET", "/livez", b"").status, 200);

    running.signal("INT");
    let ended = running.ended(Duration::from_secs(4));
    let mut answer = Vec::new();
    let closed = half.read_to_end(&mut answer);

    assert_eq!(ended.and_then(|status| status.code()), Some(0));
    assert!(closed.is_ok(), "the half call was reset: {closed:?}");
    assert_eq!(answer, b"");
    assert_eq!(running.rest(), (Vec::new(), String::new()));
}

/// A server stopped by `SIGTERM` says that it is not ready while it serves on, and then ends.
///
/// Scenario: a running server is sent `SIGTERM`, then asked `/readyz` until that is no longer 200, then `/livez` and `/v1/describe`. The times are the program's own.
///
/// Expected behavior:
/// - `/readyz` is answered 200 before the signal and comes to be answered 503 after it;
/// - the other two are still answered 200;
/// - the program ends with 0, and its address then refuses a connection.
#[test]
fn a_terminated_server_fails_readiness_and_serves_on_before_it_ends() {
    let (mut running, address) = Running::ready();
    let status = |path: &str| call(address, "GET", path, b"").status;
    let before = status("/readyz");

    running.signal("TERM");
    let unready = std::iter::repeat_with(|| status("/readyz")).find(|status| *status != 200);
    let others = ["/livez", "/v1/describe"].map(status);
    let ended = running.ended(PATIENCE);

    assert_eq!((before, unready), (200, Some(503)));
    assert_eq!(others, [200, 200]);
    assert_eq!(ended.and_then(|status| status.code()), Some(0));
    assert!(TcpStream::connect(address).is_err());
}
