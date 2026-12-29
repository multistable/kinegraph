// SPDX-License-Identifier: Apache-2.0
//! The port that a test chooses for its development server: free as it is chosen, and the test's own until its server binds it.

use std::net::TcpListener;

use crate::dev_process::{TRIED_AGAIN, free_port};

/// How many binds of port 0 a test makes to see a port handed out again: more than two of the system's rounds where it hands its ports out in their order, some 16,000 in a round, and enough where it draws them that a port let go is drawn again all but always.
const BINDS: usize = 40_000;

/// How many times a test tries to bind a port that it chose: a process that another test starts at that instant holds a copy of the listener that chose it, until its program begins.
const TRIES: usize = 10;

/// Returns the port that the system hands a bind of port 0, let go at once.
fn handed() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

/// A port that is free as it is chosen is bound by its number, as a server binds it.
///
/// Scenario: a free port is chosen, and a listener is bound to it by its number.
///
/// Expected behavior:
/// - the listener is bound, within a second.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the test waits on another process's start, and no clock is handed to it"
)]
fn a_free_port_is_bound_by_its_number() {
    let port = free_port();

    let bound = (0..TRIES).any(|_| {
        let bound = TcpListener::bind(("127.0.0.1", port)).is_ok();
        if !bound {
            std::thread::sleep(TRIED_AGAIN);
        }
        bound
    });

    assert!(bound, "{port}");
}

/// A port that is free as it is chosen is handed to no other bind of port 0 before its server binds it, so no other test and no other server chooses it.
///
/// Scenario: a free port is chosen, and then port 0 is bound 40,000 times, one after another, each let go at once.
///
/// Expected behavior:
/// - none of them is handed the port that was chosen.
#[test]
fn a_free_port_is_handed_to_no_other_bind() {
    let port = free_port();

    let again = (0..BINDS).find(|_| handed() == port);

    assert_eq!(again, None, "{port}");
}
