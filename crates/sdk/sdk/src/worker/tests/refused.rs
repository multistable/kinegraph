// SPDX-License-Identifier: Apache-2.0
//! How a worker asks a refused call again, and which refusals end it, against the test server; the rest of the twin of the Python package's `test_worker_served.py`, whose first part is `served.rs`.
//!
//! Each worker here ends where the test server refuses a `take` for good, or where a refusal that asking again does not mend ends it first.

use std::time::Duration;

use serde_json::json;

use super::desk::{Desk, PROBLEM, Reply, answered, problem, raw, unavailable};
use super::{
    NAMED, by_call, calls, done, ending, gaps, job, jobs, lines, order, plain, refusal, served,
    take, wait,
};
use crate::Worker;

/// The most that a `take` asked at once may come after the one before it.
const AT_ONCE: Duration = Duration::from_millis(500);

/// A `take` refused as `unavailable` is asked at once holding nothing open, then held again.
///
/// Scenario: a worker's first `take` is refused as `unavailable`, with a wait of one second; the next is answered with no job. Then another worker's first `take` is refused so with a wait of 2^64 - 1 seconds, past what the clock holds, and the next for good.
///
/// Expected behavior:
/// - the second `take` asks for no hold, at once: within half a second of the first;
/// - the third holds again, once the refusal's second has passed;
/// - with the wait past what the clock holds, the second `take` is asked at once all the same, and the worker ends with the refusal for good.
#[test]
fn a_take_that_the_server_has_no_room_for_is_asked_at_once_without_a_hold() {
    let desk = Desk::serving(None);
    let refused = answered(503, &unavailable(), &[PROBLEM, ("Retry-After", "1")]);
    by_call(
        &desk,
        vec![("take", refused), ("take", jobs(&[])), ("take", ending())],
    );

    let _ = served(&desk, Worker::default().carry(order()), &[]);

    let kinds = ["shop.order@1"];
    assert_eq!(
        calls(&desk),
        [take(1, 60, &kinds), take(1, 0, &kinds), take(1, 60, &kinds)]
    );
    let apart = gaps(&desk);
    assert!(apart[0] < AT_ONCE, "{apart:?}");
    assert!(apart[0] + apart[1] >= Duration::from_secs(1), "{apart:?}");

    let desk = Desk::serving(None);
    let farthest = u64::MAX.to_string();
    let refused = answered(503, &unavailable(), &[PROBLEM, ("Retry-After", &farthest)]);
    by_call(&desk, vec![("take", refused), ("take", ending())]);

    let ended = served(&desk, Worker::default().carry(order()), &[]);

    assert!(ended.is_err());
    assert_eq!(calls(&desk), [take(1, 60, &kinds), take(1, 0, &kinds)]);
    assert!(gaps(&desk)[0] < AT_ONCE);
}

/// One `take` that holds nothing is asked for each `unavailable` of one that holds (worker §5).
///
/// Scenario: a worker's first `take` is refused as `unavailable`, with no wait given, and so is the one that it asks at once holding nothing; then one is answered with no job.
///
/// Expected behavior:
/// - the second `take` holds nothing, at once, and the third holds nothing, after the first wait;
/// - the worker says once that it waits, and once that the call is answered again;
/// - the fourth holds again.
#[test]
fn a_take_that_holds_nothing_and_is_refused_as_unavailable_waits_as_any_refusal() {
    let desk = Desk::serving(None);
    let refused = || answered(503, &unavailable(), &[PROBLEM]);
    by_call(
        &desk,
        vec![
            ("take", refused()),
            ("take", refused()),
            ("take", jobs(&[])),
            ("take", ending()),
        ],
    );

    let _ = served(&desk, Worker::default().carry(order()), &[]);

    let kinds = ["shop.order@1"];
    assert_eq!(
        calls(&desk),
        [
            take(1, 60, &kinds),
            take(1, 0, &kinds),
            take(1, 0, &kinds),
            take(1, 60, &kinds)
        ]
    );
    let gaps = gaps(&desk);
    assert!(
        gaps[0] < AT_ONCE && gaps[1] >= super::QUICK.first_wait,
        "{gaps:?}"
    );
    assert_eq!(
        lines(),
        [
            "`take` is refused as `unavailable`: asking again after 0.01 seconds, and again until it is answered",
            "`take` is answered again, after 1 refusal",
        ]
    );
}

/// A `take` that the worker said it waits for is said answered once, though it held nothing.
///
/// Scenario: a worker's first `take` gets no reply; the second is refused as `unavailable`; the one asked at once holding nothing is answered with no job; the next `take` gets no reply, and the one after it is answered with no job.
///
/// Expected behavior:
/// - the worker says once that it waits, and once that it is answered, after the two refusals from the one that it said; then the count starts again, and the next wait is said anew.
#[test]
fn a_take_said_to_wait_is_said_answered_once_across_the_take_asked_at_once() {
    let desk = Desk::serving(None);
    by_call(
        &desk,
        vec![
            ("take", raw(b"")),
            ("take", answered(503, &unavailable(), &[PROBLEM])),
            ("take", jobs(&[])),
            ("take", raw(b"")),
            ("take", jobs(&[])),
            ("take", ending()),
        ],
    );

    let _ = served(&desk, Worker::default().carry(order()), &[]);

    let kinds = ["shop.order@1"];
    let held = take(1, 60, &kinds);
    assert_eq!(
        calls(&desk),
        [
            held.clone(),
            held.clone(),
            take(1, 0, &kinds),
            held.clone(),
            held.clone(),
            held
        ]
    );
    let waits = "`take` is refused as `server_unreachable`: asking again after 0.01 seconds, and again until it is answered";
    assert_eq!(
        lines(),
        [
            waits,
            "`take` is answered again, after 2 refusals",
            waits,
            "`take` is answered again, after 1 refusal",
        ]
    );
}

/// A call refused as `transient` or `unauthenticated`, or with no reply, is asked again.
///
/// Scenario: a worker's `take` is refused three times in one way, with no wait given, and then answered with no job.
///
/// Expected behavior:
/// - the `take` is asked again after each, the waits doubling from the first, as far as the last;
/// - the worker says once that it waits, and once that the call is answered again.
#[test]
fn a_refusal_that_asking_again_may_mend_is_asked_again_after_a_wait() {
    let transient = || {
        answered(
            503,
            &problem(503, "transient", "keys_unavailable", &json!({})).unwrap(),
            &[PROBLEM],
        )
    };
    let unauthenticated = || {
        answered(
            401,
            &problem(401, "unauthenticated", "unauthenticated", &json!({})).unwrap(),
            &[PROBLEM],
        )
    };
    let rows: [(&dyn Fn() -> Reply, &str); 3] = [
        (&transient, "keys_unavailable"),
        (&|| raw(b""), "server_unreachable"),
        (&unauthenticated, "unauthenticated"),
    ];
    for (refused, reason) in rows {
        let desk = Desk::serving(None);
        let before = lines().len();
        let mut replies = (0..3).map(|_| ("take", refused())).collect::<Vec<_>>();
        replies.extend([("take", jobs(&[])), ("take", ending())]);
        by_call(&desk, replies);

        let _ = served(&desk, Worker::default().carry(order()), &[]);

        assert_eq!(calls(&desk), vec![take(1, 60, &["shop.order@1"]); 5]);
        let waits = [10, 20, 20].map(Duration::from_millis);
        let gaps = gaps(&desk);
        assert!(
            gaps.iter().zip(waits).all(|(gap, wait)| *gap >= wait),
            "{reason}: {gaps:?}"
        );
        assert_eq!(
            lines().split_off(before),
            [
                format!(
                    "`take` is refused as `{reason}`: asking again after 0.01 seconds, and again until it is answered"
                ),
                "`take` is answered again, after 3 refusals".to_owned(),
            ]
        );
    }
}

/// A call refused as `not_found`, `refused`, `invalid_input` or `generic` ends the worker.
///
/// Scenario: a worker's first `take` is refused with a problem of each of the four classes.
///
/// Expected behavior:
/// - the worker ends with the refusal, with the problem's class and reason, after one `take`.
#[test]
fn a_refusal_that_asking_again_does_not_mend_ends_the_worker() {
    let rows = [
        (404, "not_found", "not_found", json!({})),
        (403, "refused", "forbidden", json!({"permission": "work"})),
        (415, "invalid_input", "unsupported_media_type", json!({})),
        (500, "generic", "internal_error", json!({})),
    ];
    for (status, class, reason, details) in rows {
        let desk = Desk::serving(None);
        desk.reply(answered(
            status,
            &problem(status, class, reason, &details).unwrap(),
            &[PROBLEM],
        ));

        let ended = refusal(served(&desk, Worker::default().carry(order()), &[]));

        assert_eq!(
            (ended.class().name(), ended.reason(), desk.asked().len()),
            (class, reason, 1)
        );
    }
}

/// Returns the refusal of a call of the worker's as `forbidden`, which names the permission `work`.
fn forbidden() -> Reply {
    let refused = problem(403, "refused", "forbidden", &json!({"permission": "work"})).unwrap();
    answered(403, &refused, &[PROBLEM])
}

/// A refusal for good of an attempt's call ends the worker as one of a `take` does.
///
/// Scenario: a worker of two slots is handed a job, whose settlement is refused as `forbidden`, while its next `take` is held.
///
/// Expected behavior:
/// - the second `take` asks for the one slot that is free;
/// - the worker ends with the settlement's refusal.
#[test]
fn a_settlement_refused_for_good_ends_the_worker() {
    let desk = Desk::serving(None);
    by_call(
        &desk,
        vec![
            ("take", jobs(&[plain("k1")])),
            ("take", jobs(&[]).late(Duration::from_secs(1))),
            ("settle", forbidden()),
        ],
    );

    let ended = refusal(served(
        &desk,
        Worker::default().carry(order()).max_jobs(2),
        &[],
    ));

    assert_eq!(
        (ended.class().name(), ended.reason()),
        ("refused", "forbidden")
    );
    let kinds = ["shop.order@1"];
    let takes = calls(&desk)
        .into_iter()
        .filter(|(name, _)| name == "take")
        .collect::<Vec<_>>();
    assert_eq!(takes, [take(2, 60, &kinds), take(1, 60, &kinds)]);
}

/// A beat refused for good ends the worker, and the work of its attempt is dropped.
///
/// Scenario: a worker's attempt waits, and its first beat is refused as `forbidden`.
///
/// Expected behavior:
/// - the worker ends with the beat's refusal, and nothing is settled;
/// - the work is dropped once, and the worker says that its beat was refused for good.
#[test]
fn a_beat_refused_for_good_cancels_the_work_and_ends_the_worker() {
    let desk = Desk::serving(None);
    by_call(
        &desk,
        vec![
            ("take", jobs(&[job("k1", "shop.wait@1", None, None, &[])])),
            ("take", jobs(&[]).late(Duration::from_secs(1))),
            ("beat", forbidden()),
        ],
    );

    let ended = refusal(served(&desk, Worker::default().carry(wait()), &[]));

    let dropped = done().1.into_iter().map(|(key, _)| key).collect::<Vec<_>>();
    assert_eq!(
        (ended.class().name(), ended.reason(), dropped),
        ("refused", "forbidden", vec!["k1".to_owned()])
    );
    assert!(!calls(&desk).iter().any(|(name, _)| name == "settle"));
    assert_eq!(
        lines(),
        [format!(
            "the work of the attempt at {NAMED} is cancelled: its beat was refused for good"
        )]
    );
}
