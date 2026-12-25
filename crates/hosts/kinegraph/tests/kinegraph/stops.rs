// SPDX-License-Identifier: Apache-2.0
//! What a server that the built program runs writes while it serves, and how it stops: at once on Ctrl-C, and after a drain on `SIGTERM`, writing `end` either way; and that what it serves never waits on its standard output (command line §1).

use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use crate::running::{PATIENCE, Running, call, opened, within};

/// The last event of a server that a signal stopped: it ended well, and nothing follows.
const END: &str = r#"{"event":"end","ok":true,"next_actions":[]}"#;

/// A server says that it is there after 15 seconds in which it wrote nothing else.
///
/// Scenario: a server is started, and its standard output is read after `ready`, while no one calls it; then it is sent `SIGINT`. This is the one test that the program writes its `heartbeat`, and it waits for it in real time; the period itself is held on a stopped clock, in the program's own tests of `serve`.
///
/// Expected behavior:
/// - nothing is written in the 14 seconds after `ready`;
/// - then `heartbeat`, alone;
/// - the program ends with 0, and its last line is `end`.
#[test]
fn a_server_says_that_it_is_there_after_15_seconds_of_nothing_else() {
    let (mut running, _address) = Running::ready();

    let early = running.line(Duration::from_secs(14));
    let beat = running.line(PATIENCE);
    running.signal("INT");
    let ended = running.ended(PATIENCE);

    assert_eq!(early, None);
    assert_eq!(beat.as_deref(), Some(r#"{"event":"heartbeat"}"#));
    assert_eq!(ended.and_then(|status| status.code()), Some(0));
    assert_eq!(running.rest().0.last().map(String::as_str), Some(END));
}

/// A server stopped by Ctrl-C ends at once, and drops a call in the middle.
///
/// Scenario: a caller sends half a head to a running server, which is then sent `SIGINT`.
///
/// Expected behavior:
/// - the program ends with 0 within 4 s, sooner than a drain would;
/// - the caller's connection is closed with no answer;
/// - the program wrote nothing after `ready` but `end`, and nothing on standard error.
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
    assert_eq!(running.rest(), (vec![END.to_owned()], String::new()));
}

/// A server stopped by `SIGTERM` says that it is not ready while it serves on, then takes no more calls, lets one in flight end, and ends.
///
/// Scenario: a running server is sent `SIGTERM`, then asked `/readyz` until that is no longer 200, then `/livez` and `/v1/describe`. Four seconds after the signal, a caller sends half a call of `/livez`. Once the address refuses a connection, it sends the rest. The times are the program's own.
///
/// Expected behavior:
/// - `/readyz` is answered 200 before the signal and comes to be answered 503 after it, while the other two are still answered 200;
/// - the program has not ended after the four seconds, and takes the late call's connection;
/// - the late call is answered 200, though new connections are refused by then;
/// - the program then ends with 0, its last line `end`.
#[test]
fn a_terminated_server_fails_readiness_and_serves_on_before_it_ends() {
    let (mut running, address) = Running::ready();
    let status = |path: &str| call(address, "GET", path, b"").status;
    let before = status("/readyz");

    running.signal("TERM");
    let unready = std::iter::repeat_with(|| status("/readyz")).find(|status| *status != 200);
    let others = ["/livez", "/v1/describe"].map(status);
    let early = running.ended(Duration::from_secs(4));
    let mut late = opened(address, b"GET /livez HTTP/1.1\r\nhost: he");
    let refused = within(PATIENCE, || TcpStream::connect(address).is_err());
    late.write_all(b"re\r\n\r\n").unwrap();
    let mut answer = String::new();
    late.read_to_string(&mut answer).unwrap();
    let ended = running.ended(PATIENCE);

    assert_eq!((before, unready), (200, Some(503)));
    assert_eq!(others, [200, 200]);
    assert_eq!(early, None, "it ended before it had served on");
    assert!(refused, "the address was still taking connections");
    assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");
    assert_eq!(ended.and_then(|status| status.code()), Some(0));
    assert_eq!(running.rest().0.last().map(String::as_str), Some(END));
}

/// A server whose standard output is full still serves, and ends on `SIGTERM` within its time to stop: no event that it writes waits there.
///
/// Scenario: a server is started with its standard output on a pipe that the test reads up to `ready`, then fills from a thread of its own until the pipe takes no more, and reads no more; `/livez` is asked; then the server is sent `SIGTERM`.
///
/// Expected behavior:
/// - `/livez` is answered 200 while the pipe is full;
/// - the program ends with 0 within 16 seconds: its 5 of serving on, at most 10 of drain, and the 1 that it waits for `end` at most;
/// - it says nothing on standard error.
#[test]
fn a_server_whose_output_is_full_serves_and_ends() {
    let (mut running, address, _reader, mut filler) = Running::held();
    let written = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&written);
    std::thread::spawn(move || {
        while filler.write_all(b"x").is_ok() {
            counted.fetch_add(1, Ordering::Relaxed);
        }
    });
    let mut last = 0;
    let full = within(PATIENCE, || {
        let now = written.load(Ordering::Relaxed);
        let still = now > 0 && now == last;
        last = now;
        still
    });

    let livez = call(address, "GET", "/livez", b"").status;
    running.signal("TERM");
    let ended = running.ended(Duration::from_secs(16));

    assert!(full, "the pipe was still taking bytes");
    assert_eq!(livez, 200);
    assert_eq!(ended.and_then(|status| status.code()), Some(0));
    assert_eq!(running.rest().1, "");
}

/// Once its standard output's reader has gone, a server says so once on standard error, writes no event more, and still ends well.
///
/// Scenario: a server is started with its standard output on a pipe that the test reads up to `ready` and then closes; `/livez` is asked; then the server is sent `SIGINT`, so that it tries to write `end`.
///
/// Expected behavior:
/// - `/livez` is answered 200;
/// - the program ends with 0;
/// - standard error is one line, which says that standard output refused an event and that no event is written after it.
#[test]
fn a_server_whose_reader_has_gone_says_so_once_and_ends() {
    let (mut running, address, reader, filler) = Running::held();
    drop((reader, filler));

    let livez = call(address, "GET", "/livez", b"").status;
    running.signal("INT");
    let ended = running.ended(PATIENCE);

    let said = running.rest().1;
    assert_eq!(livez, 200);
    assert_eq!(ended.and_then(|status| status.code()), Some(0));
    assert_eq!(said.lines().count(), 1, "{said}");
    assert!(
        said.starts_with(
            "kinegraph: standard output refused an event, and no event is written after it: "
        ),
        "{said}"
    );
}
