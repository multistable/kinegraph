// SPDX-License-Identifier: Apache-2.0
//! A call's body: read whole or off before the answer, or over its bound and left.

use kinegraph_listen::Bounds;

use crate::scripted::{Listening, QUICK, read};

/// A call's body is read off before its answer, so that its caller reads the answer and never a reset, however often it calls.
///
/// Scenario: a listener whose bound on a body is 100 KiB, more than hyper reads with a head. It is called forty times, each on a connection of its own, with a body at the bound, written whole before the answer is read.
///
/// Expected behavior:
/// - each of the forty is answered whole.
#[test]
fn a_call_s_body_is_read_off_and_its_answer_comes_whole() {
    let bounds = Bounds {
        body: 102_400,
        ..QUICK
    };
    let listening = Listening::start(bounds);
    let body = vec![b'a'; 102_400];

    let answers: Vec<String> = (0..40).map(|_| listening.call("/phase", &body)).collect();

    assert_eq!(answers, vec!["200 Serving"; 40]);
}

/// A body past its bound is not waited for: its call is answered at once.
///
/// Scenario: a listener whose bound on a body is 1 KiB, called twice. One head declares 1,025 bytes, and none of them comes. The other declares no length, and two chunks of 600 bytes come, with no end after them.
///
/// Expected behavior:
/// - each is answered, where a body within its bound that does not come whole is cut off with no answer.
#[test]
fn a_body_past_its_bound_is_not_waited_for() {
    let listening = Listening::start(QUICK);
    let mut declared =
        listening.opened(b"POST /phase HTTP/1.1\r\nhost: here\r\ncontent-length: 1025\r\n\r\n");
    let chunk = format!("258\r\n{}\r\n", "a".repeat(0x258));
    let mut chunked = listening.opened(
        format!(
            "POST /phase HTTP/1.1\r\nhost: here\r\ntransfer-encoding: chunked\r\n\r\n{chunk}{chunk}"
        )
        .as_bytes(),
    );

    assert_eq!(read(&mut declared), "200 Serving");
    assert_eq!(read(&mut chunked), "200 Serving");
}

/// A body read whole is kept as it came, and one past its bound is over, whether it declares its length or not.
///
/// Scenario: a listener whose bound on a body is 1 KiB is called with a body of 1,024 bytes, with an empty body, with one that declares 1,025 bytes and sends none, and with one that declares no length and sends 1,200 bytes in two chunks, each read whole.
///
/// Expected behavior:
/// - the first is answered with its bytes, and the empty one with none;
/// - the two past the bound are answered as over.
#[test]
fn a_body_read_whole_is_kept_and_one_past_its_bound_is_over() {
    let listening = Listening::start(QUICK);
    let at_the_bound = "b".repeat(1_024);
    let mut declared =
        listening.opened(b"POST /whole HTTP/1.1\r\nhost: here\r\ncontent-length: 1025\r\n\r\n");
    let chunk = format!("258\r\n{}\r\n", "a".repeat(0x258));
    let mut chunked = listening.opened(
        format!(
            "POST /whole HTTP/1.1\r\nhost: here\r\ntransfer-encoding: chunked\r\n\r\n{chunk}{chunk}0\r\n\r\n"
        )
        .as_bytes(),
    );

    assert_eq!(
        listening.call("/whole", at_the_bound.as_bytes()),
        format!("200 whole {at_the_bound}")
    );
    assert_eq!(listening.call("/whole", b""), "200 whole");
    assert_eq!(read(&mut declared), "200 over");
    assert_eq!(read(&mut chunked), "200 over");
}
