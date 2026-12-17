// SPDX-License-Identifier: Apache-2.0
//! The bounds on what a caller sends and holds: the size of a head, the time of a head and of a body, and the connections at once.

use std::io::Read as _;
use std::time::Duration;

use kinegraph_listen::Bounds;

use crate::scripted::{Listening, QUICK, bytes, read};

/// A head of its bound is answered, and one past it is answered 431.
///
/// Scenario: a listener whose bound on a head is 12 KiB, and on its time a minute. One caller sends a whole head of 12 KiB. Another sends one that is a byte longer. A third sends 12 KiB of a head and not its end.
///
/// Expected behavior:
/// - the first is answered by the script;
/// - each of the others is answered 431, with an empty body.
#[test]
fn a_head_past_its_bound_is_answered_431() {
    let bounds = Bounds {
        head: 12_288,
        head_time: Duration::from_secs(60),
        ..QUICK
    };
    let listening = Listening::start(bounds);
    let started = "GET /phase HTTP/1.1\r\nhost: here\r\nx-long: ";
    let heads = [
        format!("{started:a<12284}\r\n\r\n"),
        format!("{started:a<12285}\r\n\r\n"),
        format!("{started:a<12288}"),
    ];

    let answers = heads.map(|head| read(&mut listening.opened(head.as_bytes())));

    assert_eq!(answers, ["200 Serving", "431", "431"]);
}

/// A head that does not come whole in its time is cut off with no answer.
///
/// Scenario: a listener whose bound on a head's time is a quarter of a second, and on a body's a minute. A caller sends half a head and stops.
///
/// Expected behavior:
/// - its connection is closed with no answer.
#[test]
fn a_slow_head_is_cut_off() {
    let bounds = Bounds {
        body_time: Duration::from_secs(60),
        ..QUICK
    };
    let listening = Listening::start(bounds);

    let mut slow = listening.opened(b"POST /phase HTTP/1.1\r\nhost: he");

    assert_eq!(read(&mut slow), "");
}

/// A body that does not come whole in its time is cut off with no answer.
///
/// Scenario: a listener whose bound on a body's time is a quarter of a second, and on a head's a minute. A caller sends a whole head that declares 40 bytes of body, sends 10 and stops.
///
/// Expected behavior:
/// - its connection is closed with no answer.
#[test]
fn a_slow_body_is_cut_off() {
    let bounds = Bounds {
        head_time: Duration::from_secs(60),
        ..QUICK
    };
    let listening = Listening::start(bounds);
    let call = bytes("/phase", &[b'a'; 40]);

    let mut slow = listening.opened(&call[..call.len() - 30]);

    assert_eq!(read(&mut slow), "");
}

/// Past the bound on connections a caller waits for a slot, and is answered once one closes.
///
/// Scenario: a listener of two connections, both held by calls that the test lets go. Then a third call is sent whole, and a tenth of a second passes. One held call is let go.
///
/// Expected behavior:
/// - nothing is answered to the third call while both are held;
/// - the held call that is let go is answered, and the third then, the other still held.
#[test]
fn a_caller_past_the_bound_waits_for_a_slot() {
    let bounds = Bounds {
        connections: 2,
        ..QUICK
    };
    let listening = Listening::start(bounds);
    let mut held = [bytes("/held", b""), bytes("/held", b"")].map(|call| {
        let stream = listening.opened(&call);
        listening.holds();
        stream
    });
    let mut third = listening.opened(&bytes("/phase", b""));
    let patient = third.read_timeout().unwrap();
    third
        .set_read_timeout(Some(Duration::from_millis(100)))
        .unwrap();
    let early = third.read(&mut [0_u8; 1]);
    third.set_read_timeout(patient).unwrap();

    listening.let_go();
    let first = read(&mut held[0]);
    let answered = read(&mut third);

    assert!(early.is_err(), "the third was answered: {early:?}");
    assert_eq!(first, "200 let go");
    assert_eq!(answered, "200 Serving");
}
