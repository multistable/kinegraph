// SPDX-License-Identifier: Apache-2.0
//! Two writes of the local runner's own port made at once, through two connections to one database, count once: of two steps that take one occurrence, two hand-outs of one attempt, two settlements of one attempt and two firings of one timer, one is kept and the other refused, as though they came one after the other.

use std::num::NonZeroU64;
use std::sync::Arc;

use at_once::at_once;
use kept_live_runs::{KeptLiveRuns, NotFired, NotHandedOut, NotSettled, NotStepped, Timers};
use kept_runs::KeptRuns;
use kinegraph_runs_sqlite::Tables;
use runs::{Instant, TimerKey};

use crate::files::{connection, database};
use crate::made::shop;
use crate::racing::raced;
use crate::shared::PATIENT;
use crate::walked::Walk;

/// Returns the instant `seconds` past noon on 24 December 2026.
fn at(seconds: u64) -> Instant {
    let noon: Instant = "2026-12-24T12:00:00Z".parse().unwrap();
    noon.later_by(std::time::Duration::from_secs(seconds))
}

/// Returns `answers` in the order of `first` and then any other: so that of two answers, whichever was made first, the one that is kept comes first.
fn kept_first<T: PartialEq>((one, other): (T, T), first: &T) -> (T, T) {
    if other == *first {
        (other, one)
    } else {
        (one, other)
    }
}

/// Of two steps that take one occurrence at once, one is kept, and the other is refused as not the next.
///
/// Scenario: a run of the thin workflow, `a`, is started; while a third connection holds the write lock, two adapters each make its first step, on two threads.
///
/// Expected behavior:
/// - one is kept and the other answered as not the next;
/// - the run has taken one occurrence, and holds one attempt.
#[test]
fn of_two_steps_that_take_one_occurrence_at_once_one_is_kept() {
    let path = database("two-steps");
    let (mut a, start) = Walk::start("thin_big", "a", at(0));
    let tables = Tables::new(connection(&path, PATIENT));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    let step = Arc::new(a.step());
    let stepping = || {
        let step = Arc::clone(&step);
        move |own: &Tables| at_once(own.step(&shop(), &step))
    };

    let answers = raced(&path, Tables::new, stepping(), stepping());

    let ok = Some(Ok(()));
    let live = at_once(tables.live()).unwrap().unwrap();
    let attempts: i64 = connection(&path, PATIENT)
        .query_row("SELECT count(*) FROM runs_attempts", [], |row| row.get(0))
        .unwrap();
    assert_eq!(
        (kept_first(answers, &ok), live[0].taken, attempts),
        ((ok, Some(Err(NotStepped::NotNext))), NonZeroU64::new(1), 1)
    );
}

/// Of two hand-outs of one attempt at once, one is kept, and the other is refused as of an attempt that does not wait.
///
/// Scenario: a run of the thin workflow, `a`, is started and stepped; while a third connection holds the write lock, two adapters each hand its attempt out, on two threads.
///
/// Expected behavior:
/// - one is kept and the other answered as of an attempt that does not wait;
/// - the attempt is handed out at the hand-out's instant.
#[test]
fn of_two_hand_outs_of_one_attempt_at_once_one_is_kept() {
    let path = database("two-hand-outs");
    let (mut a, start) = Walk::start("thin_big", "a", at(0));
    let tables = Tables::new(connection(&path, PATIENT));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &a.step())).unwrap().unwrap();
    let hand_out = Arc::new(a.hand_out(at(0)));
    let handing = || {
        let hand_out = Arc::clone(&hand_out);
        move |own: &Tables| at_once(own.hand_out(&shop(), &hand_out))
    };

    let answers = raced(&path, Tables::new, handing(), handing());

    let ok = Some(Ok(()));
    let kept = at_once(tables.attempt(&shop(), &a.attempt().key))
        .unwrap()
        .unwrap();
    assert_eq!(
        (kept_first(answers, &ok), kept.unwrap().handed_out_at),
        ((ok, Some(Err(NotHandedOut::NotWaiting))), Some(at(0)))
    );
}

/// Of two settlements of one attempt at once, one is recorded, and the other is refused as of an attempt that has ended.
///
/// Scenario: a run of the thin workflow, `a`, is started and stepped, and its attempt handed out; while a third connection holds the write lock, two adapters each record the worker's settlement of it, on two threads.
///
/// Expected behavior:
/// - one is recorded as the run's occurrence numbered 2, and the other answered as ended;
/// - the run holds two occurrences, its start's `started` and the settlement.
#[test]
fn of_two_settlements_of_one_attempt_at_once_one_is_recorded() {
    let path = database("two-settlements");
    let (mut a, start) = Walk::start("thin_big", "a", at(0));
    let tables = Tables::new(connection(&path, PATIENT));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &a.step())).unwrap().unwrap();
    at_once(tables.hand_out(&shop(), &a.hand_out(at(0))))
        .unwrap()
        .unwrap();
    let called = Arc::new((
        a.run.clone(),
        a.attempt().key.clone(),
        a.settlement("refund"),
    ));
    let settling = || {
        let called = Arc::clone(&called);
        move |own: &Tables| {
            let (run, key, settlement) = &*called;
            at_once(own.record_settled(&shop(), run, key, settlement, at(1)))
        }
    };

    let answers = raced(&path, Tables::new, settling(), settling());

    let two = Some(Ok(NonZeroU64::new(2).unwrap()));
    let occurrences = at_once(tables.occurrences(&shop(), &a.run))
        .unwrap()
        .unwrap();
    assert_eq!(
        (kept_first(answers, &two), occurrences.recorded.len()),
        ((two, Some(Err(NotSettled::Ended))), 2)
    );
}

/// Of two firings of one timer at once, one is recorded, and the other is refused as of a timer that is not set.
///
/// Scenario: a run of two waits, `b`, is started and stepped, which sets its two timers; while a third connection holds the write lock, two adapters each record that its first timer fired, on two threads.
///
/// Expected behavior:
/// - one is recorded as the run's occurrence numbered 2, and the other answered as of a timer that is not set;
/// - one timer of the run is left.
#[test]
fn of_two_firings_of_one_timer_at_once_one_is_recorded() {
    let path = database("two-firings");
    let (mut b, start) = Walk::start("two_waits", "b", at(0));
    let tables = Tables::new(connection(&path, PATIENT));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &b.step())).unwrap().unwrap();
    let Some(Ok(Timers { came, next: _ })) = at_once(tables.timers(at(3600))) else {
        panic!("the timers of `b` are not read");
    };
    let called: Arc<(runs::RunId, TimerKey)> = Arc::new((b.run.clone(), came[0].key.clone()));
    let firing = || {
        let called = Arc::clone(&called);
        move |own: &Tables| {
            let (run, key) = &*called;
            at_once(own.record_fired(&shop(), run, key, at(30)))
        }
    };

    let answers = raced(&path, Tables::new, firing(), firing());

    let two = Some(Ok(NonZeroU64::new(2).unwrap()));
    let left = at_once(tables.timers(at(3600)))
        .unwrap()
        .unwrap()
        .came
        .len();
    assert_eq!(
        (kept_first(answers, &two), left),
        ((two, Some(Err(NotFired::NotSet))), 1)
    );
}
