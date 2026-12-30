// SPDX-License-Identifier: Apache-2.0
//! An attempt's first limit, worked out in the one place that works it out: as it waits, as it is handed out to a worker or to none, and at a beat; the word that a store writes for each limit; and a first limit read back.

use std::num::NonZeroU32;
use std::time::Duration;

use access::Space;
use kinegraph_kept_live_runs::instants::compared;
use kinegraph_kept_live_runs::walking::{Kit, Walk};
use kinegraph_kept_live_runs::{FirstLimit, Limit, deadline, limit_of};
use runs::record::Worker;
use runs::{Attempt, Instant, LimitFailure};

/// Returns the instant at which the tests hand an attempt out.
fn handed_out_at() -> Instant {
    "2026-12-24T09:00:00Z".parse().unwrap()
}

/// Returns the instant `seconds` after [`handed_out_at`].
fn later(seconds: u64) -> Instant {
    handed_out_at().later_by(Duration::from_secs(seconds))
}

/// Returns `seconds` as a timeout.
fn timeout(seconds: u32) -> NonZeroU32 {
    NonZeroU32::new(seconds).unwrap()
}

/// Returns the worker that an attempt is handed out to.
fn worker() -> Worker {
    Worker {
        name: "refunds-1".to_owned(),
        build: "4fc4313".to_owned(),
    }
}

/// Returns the first limit `limit` at `at`.
const fn first(limit: Limit, at: Instant) -> FirstLimit {
    FirstLimit { limit, at }
}

/// Returns the attempt that the first step of a run of the thin workflow asks for, at its node `refund`.
fn refund() -> Attempt {
    let kit = Kit::new().unwrap();
    let space: Space = "shop".parse().unwrap();
    let mut walk = Walk::start(&kit.thin, &space, "limits", handed_out_at()).unwrap();
    let (_, stepped) = walk.next_step().unwrap();
    walk.stepped(stepped);
    walk.attempt("refund").unwrap().clone()
}

/// An attempt that waits passes its wait its `timeout_seconds` after its `not_before`, which is its ready instant, however long that is.
///
/// Scenario: the thin run's first attempt, ready ten seconds in, with a timeout of 1 second and of 4,294,967,295 seconds, the most that a timeout takes.
///
/// Expected behavior:
/// - its first limit is its wait, 11 seconds in and 4,294,967,305 seconds in.
#[test]
fn an_attempt_that_waits_passes_its_wait_its_timeout_after_its_ready_instant() {
    let ready = Attempt {
        not_before: later(10),
        ..refund()
    };
    let waits = [1, u32::MAX].map(|seconds| {
        FirstLimit::waiting(&Attempt {
            timeout_seconds: timeout(seconds),
            ..ready.clone()
        })
    });
    assert_eq!(
        waits,
        [
            first(Limit::Wait, later(11)),
            first(Limit::Wait, later(u64::from(u32::MAX) + 10))
        ]
    );
}

/// Of an attempt handed out to a worker, the earlier of its 90 seconds with no beat and its deadline comes first, and a beat moves the 90 seconds alone.
///
/// Scenario: attempts of 60 and of 300 seconds handed out to a worker; the one of 300 seconds then beaten 60 seconds in, and again 250 seconds in; and its deadline, once first, beaten 100 seconds in.
///
/// Expected behavior:
/// - the one of 60 seconds passes its deadline first, 60 seconds in, and the one of 300 seconds its 90 seconds, 90 seconds in;
/// - beaten 60 seconds in, it is lost 150 seconds in; beaten 250 seconds in, its deadline, 300 seconds in, comes first;
/// - its deadline beaten 100 seconds in stays its deadline, 300 seconds in.
#[test]
fn of_an_attempt_handed_to_a_worker_the_earlier_of_its_90_seconds_and_its_deadline_comes_first() {
    let worker = worker();
    let short = FirstLimit::handed_out(Some(&worker), handed_out_at(), timeout(60));
    let long = FirstLimit::handed_out(Some(&worker), handed_out_at(), timeout(300));
    let beaten = long.beaten(handed_out_at(), later(60), timeout(300));
    let late = beaten.beaten(handed_out_at(), later(250), timeout(300));
    let again = late.beaten(handed_out_at(), later(100), timeout(300));
    assert_eq!(
        [short, long, beaten, late, again],
        [
            first(Limit::Deadline, later(60)),
            first(Limit::Lost, later(90)),
            first(Limit::Lost, later(150)),
            first(Limit::Deadline, later(300)),
            first(Limit::Deadline, later(300)),
        ]
    );
}

/// Where an attempt's 90 seconds and its deadline come at one instant, its deadline comes first.
///
/// Scenario: an attempt of 90 seconds handed out to a worker; and one of 300 seconds handed out to a worker and beaten 210 seconds in.
///
/// Expected behavior:
/// - each passes its deadline first, 90 and 300 seconds in.
#[test]
fn where_its_90_seconds_and_its_deadline_come_at_one_instant_its_deadline_comes_first() {
    let worker = worker();
    let ninety = FirstLimit::handed_out(Some(&worker), handed_out_at(), timeout(90));
    let long = FirstLimit::handed_out(Some(&worker), handed_out_at(), timeout(300));
    let beaten = long.beaten(handed_out_at(), later(210), timeout(300));
    assert_eq!(
        [ninety, beaten],
        [
            first(Limit::Deadline, later(90)),
            first(Limit::Deadline, later(300))
        ]
    );
}

/// An attempt handed out to no worker, as the server's own work is, has its deadline alone as its first limit, however long its timeout, and a beat leaves it.
///
/// Scenario: attempts of 300 seconds and of 4,294,967,295 seconds handed out to no worker; the first then beaten 10 seconds in; and the deadline of each.
///
/// Expected behavior:
/// - each passes its deadline first, 300 and 4,294,967,295 seconds in, which `deadline` gives too, and never its 90 seconds;
/// - beaten, the first is as it was.
#[test]
fn an_attempt_handed_to_no_worker_has_its_deadline_alone_and_a_beat_leaves_it() {
    let short = FirstLimit::handed_out(None, handed_out_at(), timeout(300));
    let long = FirstLimit::handed_out(None, handed_out_at(), timeout(u32::MAX));
    let beaten = short.beaten(handed_out_at(), later(10), timeout(300));
    assert_eq!(
        [short, long, beaten],
        [
            first(Limit::Deadline, later(300)),
            first(Limit::Deadline, later(u64::from(u32::MAX))),
            first(Limit::Deadline, later(300)),
        ]
    );
    assert_eq!(
        [300, u32::MAX].map(|seconds| deadline(handed_out_at(), timeout(seconds))),
        [later(300), later(u64::from(u32::MAX))]
    );
}

/// A beat at an instant before the latest beat's leaves the 90 seconds as they are, counted from the latest; a wait is left as it is.
///
/// Scenario: an attempt of 300 seconds handed out to a worker and beaten 60 seconds in, then beaten 30 seconds in; and the wait of an attempt beaten.
///
/// Expected behavior:
/// - it is lost 150 seconds in, 90 seconds after the latest beat's instant;
/// - the wait is as it was.
#[test]
fn a_beat_before_the_latest_leaves_the_90_seconds_and_a_wait_as_they_are() {
    let worker = worker();
    let long = FirstLimit::handed_out(Some(&worker), handed_out_at(), timeout(300));
    let beaten = long.beaten(handed_out_at(), later(60), timeout(300));
    let earlier = beaten.beaten(handed_out_at(), later(30), timeout(300));
    let waits = first(Limit::Wait, later(60));
    assert_eq!(
        [
            earlier,
            waits.beaten(handed_out_at(), later(10), timeout(300))
        ],
        [first(Limit::Lost, later(150)), waits]
    );
}

/// Beats at one set of instants keep one first limit, whatever the order in which they are kept.
///
/// Scenario: an attempt of 300 seconds handed out to a worker, beaten 60, 140, 220 and then 100 seconds in, and 60, 140, 100 and then 220 seconds in; and beaten 100, 140 and then 60 seconds in, and 60, 100 and then 140 seconds in.
///
/// Expected behavior:
/// - beaten up to 220 seconds in, in either order, it passes its deadline first, 300 seconds in, since its latest beat's 90 seconds, 310 seconds in, are past it;
/// - beaten up to 140 seconds in, in either order, it is lost 230 seconds in, 90 seconds after its latest beat.
#[test]
fn beats_kept_in_either_order_keep_one_limit() {
    let worker = worker();
    let long = FirstLimit::handed_out(Some(&worker), handed_out_at(), timeout(300));
    let beaten = |order: &[u64]| {
        (order.iter()).fold(long, |kept, seconds| {
            kept.beaten(handed_out_at(), later(*seconds), timeout(300))
        })
    };
    assert_eq!(
        [
            beaten(&[60, 140, 220, 100]),
            beaten(&[60, 140, 100, 220]),
            beaten(&[100, 140, 60]),
            beaten(&[60, 100, 140]),
        ],
        [
            first(Limit::Deadline, later(300)),
            first(Limit::Deadline, later(300)),
            first(Limit::Lost, later(230)),
            first(Limit::Lost, later(230)),
        ]
    );
}

/// Each limit is the failure past a limit that the engine makes of an attempt past it.
///
/// Scenario: the wait, the 90 seconds and the deadline.
///
/// Expected behavior:
/// - the wait is `NoWorker`, the 90 seconds `Lost` and the deadline `TimedOut`.
#[test]
fn each_limit_is_the_failure_past_it() {
    let rows = [
        (Limit::Wait, LimitFailure::NoWorker),
        (Limit::Lost, LimitFailure::Lost),
        (Limit::Deadline, LimitFailure::TimedOut),
    ];
    for (limit, failure) in rows {
        assert_eq!(limit.failure(), failure, "{limit:?}");
    }
}

/// A limit past the last instant that an instant holds is that last instant.
///
/// Scenario: an attempt of 4,294,967,295 seconds handed out to a worker a second before the last instant.
///
/// Expected behavior:
/// - its deadline is the last instant, and so are its 90 seconds, so its first limit is its deadline there.
#[test]
fn a_limit_past_the_last_instant_is_the_last_instant() {
    let last: Instant = "9999-12-31T23:59:59.999999999Z".parse().unwrap();
    let before: Instant = "9999-12-31T23:59:58.999999999Z".parse().unwrap();
    let worker = worker();
    assert_eq!(
        (
            deadline(before, timeout(u32::MAX)),
            FirstLimit::handed_out(Some(&worker), before, timeout(u32::MAX))
        ),
        (last, first(Limit::Deadline, last))
    );
}

/// Each limit has its word, which reads back as that limit, and a text that is no limit's word reads as none.
///
/// Scenario: the words of the wait, the 90 seconds and the deadline, and `Lost` and an empty text, each read back.
///
/// Expected behavior:
/// - the words are `wait`, `lost` and `deadline`;
/// - each word reads back as its limit;
/// - `Lost` and the empty text read as none.
#[test]
fn each_limit_s_word_reads_back_as_that_limit() {
    let limits = [Limit::Wait, Limit::Lost, Limit::Deadline];
    assert_eq!(limits.map(Limit::word), ["wait", "lost", "deadline"]);
    assert_eq!(limits.map(|limit| limit_of(limit.word())), limits.map(Some));
    assert_eq!([limit_of("Lost"), limit_of("")], [None, None]);
}

/// A first limit reads back from its word and its instant as a store writes them, and from no other two texts.
///
/// Scenario: the 90 seconds, ten seconds in, written by its word and its instant as a statement compares it, are read back; then with `Lost` in the word's place, and with the instant as the format writes it, with no fraction.
///
/// Expected behavior:
/// - the first reads back as that limit at that instant;
/// - the two others read as none.
#[test]
fn a_first_limit_reads_back_from_its_word_and_its_instant() {
    let at = compared(later(10));
    assert_eq!(
        [
            FirstLimit::written("lost", &at),
            FirstLimit::written("Lost", &at),
            FirstLimit::written("lost", &later(10).to_string()),
        ],
        [Some(first(Limit::Lost, later(10))), None, None]
    );
}
