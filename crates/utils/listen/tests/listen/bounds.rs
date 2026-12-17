// SPDX-License-Identifier: Apache-2.0
//! The bounds on what a caller sends and holds: the size of a head, the time of a head and of a body, and the connections at once.

use std::io::Read as _;
use std::time::Duration;

use kinegraph_listen::Bounds;

use crate::scripted::{Listening, QUICK, bytes, read};

/// A head that reaches its bound with no end is answered 431, and its call is not.
///
/// Scenario: a listener whose bound on a head is 16 KiB. One caller sends 16 KiB of a head and not its end, so that nothing that it sent is left unread. Another sends a whole head of a little less.
///
/// Expected behavior:
/// - the first is answered 431, with an empty body, before the bound on a head's time;
/// - the second is answered by the script.
#[test]
fn a_head_that_reaches_its_bound_is_answered_431() {
    let patient = Bounds {
        head_time: Duration::from_secs(60),
        ..QUICK
    };
    let listening = Listening::start(patient);
    let started = "GET /phase HTTP/1.1\r\nhost: here\r\nx-long: ";
    let endless = format!("{started:a<16384}");
    let whole = format!("{started:a<16000}\r\n\r\n");

    assert_eq!(read(&mut listening.opened(endless.as_bytes())), "431");
    assert_eq!(read(&mut listening.opened(whole.as_bytes())), "200 Serving");
}

/// A head or a body that does not come whole in its time is cut off with no answer, and another caller is served meanwhile.
///
/// Scenario: a listener whose bounds on a head's and a body's time are a quarter of a second. One caller sends half a head and stops. Another sends a whole head that declares 40 bytes of body, and sends 10. The call of a third comes whole.
///
/// Expected behavior:
/// - the whole call is answered;
/// - each slow caller's connection is closed with no answer.
#[test]
fn a_slow_head_and_a_slow_body_are_cut_off() {
    let listening = Listening::start(QUICK);
    let mut slow_head = listening.opened(b"POST /phase HTTP/1.1\r\nhost: he");
    let call = bytes("/phase", &[b'a'; 40]);
    let mut slow_body = listening.opened(&call[..call.len() - 30]);

    let answered = listening.call("/phase", b"whole");
    let cut = [read(&mut slow_head), read(&mut slow_body)];

    assert_eq!(answered, "200 Serving");
    assert_eq!(cut, ["", ""]);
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
