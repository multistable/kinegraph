// SPDX-License-Identifier: Apache-2.0
//! A listener's stop: at once, and after a drain.

use std::time::{Duration, Instant};

use kinegraph_listen::{Bounds, Phase, Stop};

use crate::scripted::{Listening, QUICK, bytes, read};

/// A stop at once drops what the listener holds, a call in the middle among it, and its run returns.
///
/// Scenario: a listener whose bound on a drain's time is a minute, which holds one call that is never let go, stopped now.
///
/// Expected behavior:
/// - its run returns, long before that minute;
/// - the held call's connection is closed with no answer;
/// - a connection to its address is then refused.
#[test]
fn a_stop_now_drops_what_it_holds() {
    let bounds = Bounds {
        drain_time: Duration::from_secs(60),
        ..QUICK
    };
    let mut listening = Listening::start(bounds);
    let mut held = listening.opened(&bytes("/held", b""));
    listening.holds();

    listening.stop(Stop::Now);

    assert!(listening.ran());
    assert_eq!(read(&mut held), "");
    assert!(listening.refuses());
}

/// A listener stopped to drain says so at once while it serves on, then accepts no more, and lets a call in flight end.
///
/// Scenario: a listener that holds one call, stopped to drain for half a second. It is asked its phase until it no longer serves, then its address until it refuses. Then the held call is let go.
///
/// Expected behavior:
/// - a call made while it drains is answered, its phase `Draining`;
/// - its address refuses no sooner than the half second that it was given, its phase still `Draining`;
/// - the held call is then answered whole, and the run returns.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "how long the drain served on is what the test holds, and no clock is handed to it"
)]
fn a_drain_serves_on_then_lets_calls_end() {
    let mut listening = Listening::start(QUICK);
    let mut held = listening.opened(&bytes("/held", b""));
    listening.holds();

    let (given, stopped) = (Duration::from_millis(500), Instant::now());
    listening.stop(Stop::Draining(given));
    let draining = std::iter::repeat_with(|| listening.call("/phase", b""))
        .find(|phase| phase != "200 Serving");
    let refused = listening.refuses();
    let served_on = stopped.elapsed();
    let closing = listening.phases.now();
    listening.let_go();

    assert_eq!(draining.as_deref(), Some("200 Draining"));
    assert!(refused, "the address was still taking connections");
    assert!(served_on >= given, "it served on for {served_on:?}");
    assert_eq!(closing, Phase::Draining);
    assert_eq!(read(&mut held), "200 let go");
    assert!(listening.ran());
}

/// A call that does not end within the bound on a drain's time is dropped, so that a stop ends.
///
/// Scenario: a listener whose bound on a drain's time is a tenth of a second, holding a call that is never let go, stopped to drain for no time.
///
/// Expected behavior:
/// - its run returns;
/// - the held call's connection is closed with no answer.
#[test]
fn a_drain_drops_a_call_past_its_time() {
    let bounds = Bounds {
        drain_time: Duration::from_millis(100),
        ..QUICK
    };
    let mut listening = Listening::start(bounds);
    let mut held = listening.opened(&bytes("/held", b""));
    listening.holds();

    listening.stop(Stop::Draining(Duration::ZERO));

    assert!(listening.ran());
    assert_eq!(read(&mut held), "");
}
