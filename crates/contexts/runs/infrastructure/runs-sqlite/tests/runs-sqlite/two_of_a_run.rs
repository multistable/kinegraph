// SPDX-License-Identifier: Apache-2.0
//! Two calls of the local runner's own port for one run, made at once through two connections to one database, each another call: two recordings, a step and a hand-out made from one record, and a settlement and a hand-out of one attempt each end as though they came one after the other; and a read made during a step reads the run as it was before the step or as it is after it, never between.

use std::fmt::Debug;
use std::num::NonZeroU64;
use std::path::Path;
use std::sync::Arc;

use at_once::at_once;
use kept_live_runs::walking::Walk;
use kept_live_runs::{KeptLiveRuns, Occurrences};
use kept_runs::KeptRuns;
use kinegraph_runs_sqlite::Tables;
use runs::Occurrence;

use crate::files::{at, connection, database};
use crate::made::shop;
use crate::racing::{inside, raced};
use crate::shared::PATIENT;
use crate::two_at_once::kept_first;
use crate::walked::{Walking, begin, made};

/// Returns `answer` as it is written, so that two calls of other answers can be raced and compared.
fn said<T: Debug>(answer: T) -> String {
    format!("{answer:?}")
}

/// Returns, of the run `run` in `shop` that the database at `path` holds, the number of its record and the number of the last occurrence that it took, 0 where it took none.
fn held(path: &Path, run: &str) -> (i64, i64) {
    connection(path, PATIENT)
        .query_row(
            "SELECT number, (SELECT coalesce(max(taken), 0) FROM runs_progress WHERE run = ?1) \
             FROM runs_records WHERE run = ?1",
            [run],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap()
}

/// Of two recordings for one run at once, both are recorded, numbered one after the other.
///
/// Scenario: a run of two waits, `b`, is started and stepped, which sets its two timers; while a third connection holds the write lock, two adapters each record that one of its timers fired, the first and the second, on two threads.
///
/// Expected behavior:
/// - the two are numbered 2 and 3, in either order;
/// - the run holds three occurrences, and no timer is left.
#[test]
fn of_two_recordings_for_one_run_at_once_both_are_numbered_in_turn() {
    let path = database("two-recordings");
    let made = made();
    let (mut b, start) = begin(&made.two_waits, "b", at(0));
    let tables = Tables::new(connection(&path, PATIENT));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &b.step())).unwrap().unwrap();
    let firing = |node: &str| {
        let (run, key) = (b.run.clone(), b.timer(node));
        move |own: &Tables| at_once(own.record_fired(&shop(), &run, &key, at(60)))
    };

    let (one, other) = raced(&path, Tables::new, firing("early"), firing("late"));

    let mut numbers = [one, other].map(|answer| answer.unwrap().unwrap().get());
    numbers.sort_unstable();
    let occurrences = at_once(tables.occurrences(&shop(), &b.run))
        .unwrap()
        .unwrap();
    let left = at_once(tables.timers(at(3600))).unwrap().unwrap().came;
    assert_eq!(
        (numbers, occurrences.recorded.len(), left.len()),
        ([2, 3], 3, 0)
    );
}

/// Of a step and a hand-out of one run made from one record at once, one is kept, and the other is refused as made from a record that the store no longer holds.
///
/// Scenario: a run of the suite's own document, `a`, is started and stepped, which opens two attempts and sets a timer, and its timer's firing is recorded; while a third connection holds the write lock, one adapter makes the step that takes the firing, and another hands out the attempt at `refund`, both made from the record after the first step, on two threads.
///
/// Expected behavior:
/// - one answers that it is kept and the other that the store no longer holds the record that it was made from;
/// - the record is numbered one past the one that both were made from, and the run took the firing exactly where the step was kept, and holds the attempt handed out exactly where the hand-out was.
#[test]
fn of_a_step_and_a_hand_out_made_from_one_record_at_once_one_is_kept() {
    let path = database("step-and-hand-out");
    let made = made();
    let (mut a, start) = begin(&made.both, "a", at(0));
    let tables = Tables::new(connection(&path, PATIENT));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &a.step())).unwrap().unwrap();
    let key = a.timer("pause");
    at_once(tables.record_fired(&shop(), &a.run, &key, at(30)))
        .unwrap()
        .unwrap();
    a.recorded(Occurrence::TimerFired { key }, at(30));
    let (number, _) = held(&path, "a");
    let refund = a.attempt("refund").unwrap().key.clone();
    let hand_out = a.hand_out("refund", Some(&made.worker), at(31)).unwrap().0;
    let step = a.step();

    let answers = raced(
        &path,
        Tables::new,
        move |own: &Tables| said(at_once(own.step(&shop(), &step))),
        move |own: &Tables| said(at_once(own.hand_out(&shop(), &hand_out))),
    );

    let (ok, not_held) = (said(Some(Ok::<(), ()>(()))), "Some(Err(Moved))".to_owned());
    let stepped = answers.0 == ok;
    let (kept, taken) = held(&path, "a");
    let handed_out = (at_once(tables.attempt(&shop(), &refund)).unwrap().unwrap())
        .is_some_and(|attempt| attempt.handed_out_at.is_some());
    assert_eq!(
        (kept_first(answers, &ok), kept, taken, handed_out),
        (
            (ok, not_held),
            number + 1,
            if stepped { 2 } else { 1 },
            !stepped
        )
    );
}

/// Of the engine's settlement and a hand-out of one attempt at once, the settlement is recorded, and the hand-out is kept only where it came first.
///
/// Scenario: a run of the thin workflow, `a`, is started and stepped, which opens its attempt; while a third connection holds the write lock, one adapter records the engine's settlement of the attempt, and another hands it out, on two threads.
///
/// Expected behavior:
/// - the settlement is recorded as the run's occurrence numbered 2;
/// - the hand-out is kept, or refused as of an attempt that does not wait; the attempt is ended, and handed out exactly where the hand-out was kept.
#[test]
fn of_a_settlement_and_a_hand_out_of_one_attempt_at_once_the_settlement_is_recorded() {
    let path = database("settlement-and-hand-out");
    let made = made();
    let (mut a, start) = begin(&made.thin, "a", at(0));
    let tables = Tables::new(connection(&path, PATIENT));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &a.step())).unwrap().unwrap();
    let key = a.attempt("refund").unwrap().key.clone();
    let hand_out = a.handing(at(0));
    let (run, settling, no_worker) = (a.run.clone(), key.clone(), made.no_worker.clone());

    let (settled, handed) = raced(
        &path,
        Tables::new,
        move |own: &Tables| {
            said(at_once(own.record_settled(
                &shop(),
                &run,
                &settling,
                &no_worker,
                at(1),
            )))
        },
        move |own: &Tables| said(at_once(own.hand_out(&shop(), &hand_out))),
    );

    let kept = at_once(tables.attempt(&shop(), &key))
        .unwrap()
        .unwrap()
        .unwrap();
    let two = said(Some(Ok::<NonZeroU64, ()>(NonZeroU64::new(2).unwrap())));
    let ok = said(Some(Ok::<(), ()>(())));
    assert!(
        handed == ok || handed == "Some(Err(NotWaiting))",
        "{handed}"
    );
    assert_eq!(
        (settled, kept.ended, kept.handed_out_at.is_some()),
        (two, true, handed == ok)
    );
}

/// Returns `a`, a run of the thin workflow in a new database of its own at `path`, walked to its attempt handed out and its settlement recorded, with the step that takes the settlement and ends the run, and what the adapter reads of its occurrences before that step.
fn before_its_end(path: &Path) -> (kept_live_runs::StepWrite, Occurrences, runs::RunId) {
    let made = made();
    let tables = Tables::new(connection(path, PATIENT));
    let mut a: Walk<'_> = settled(&tables, &made);
    let read = at_once(tables.occurrences(&shop(), &a.run))
        .unwrap()
        .unwrap();
    (a.step(), read, a.run.clone())
}

/// Walks `a` of the thin workflow in `tables` to its attempt handed out and its settlement recorded; returns the walk.
fn settled<'a>(tables: &Tables, made: &'a kept_live_runs::walking::Made) -> Walk<'a> {
    let (mut a, start) = begin(&made.thin, "a", at(0));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &a.step())).unwrap().unwrap();
    at_once(tables.hand_out(&shop(), &a.handing(at(0))))
        .unwrap()
        .unwrap();
    let key = a.attempt("refund").unwrap().key.clone();
    let settlement = made.refunded.clone();
    at_once(tables.record_settled(&shop(), &a.run, &key, &settlement, at(1)))
        .unwrap()
        .unwrap();
    a.recorded(Occurrence::AttemptSettled { key, settlement }, at(1));
    a
}

/// A read during a step that ends its run reads the run's occurrences as they were before the step, or as they are after it, and never some of each.
///
/// Scenario: for each count of the instructions that SQLite runs, from 1, in a new database, a run of the thin workflow, `a`, is walked to its attempt handed out and its settlement recorded, and its occurrences are read; then its occurrences are read again through an adapter whose connection, once it has run that count of instructions, has another adapter make the step that takes the settlement and ends the run. The counts end at the first at which the read is done before the step is made.
///
/// Expected behavior:
/// - each step made during a read is kept, and each such read gives the occurrences as they were before it, two of them with one taken, or as they are after it, none;
/// - the step is made during the read at more than one count.
#[test]
fn a_read_during_a_step_reads_the_run_before_the_step_or_after_it() {
    let mut made_inside = 0;
    for count in 1.. {
        let path = database(&format!("read-during-a-step-{count}"));
        let (step, before, run) = before_its_end(&path);
        let mut own = connection(&path, PATIENT);
        let other = Tables::new(connection(&path, PATIENT));
        let step = Arc::new(step);
        let stepping = Arc::clone(&step);
        let made = inside(&mut own, count, move || {
            at_once(other.step(&shop(), &stepping))
        });
        let read = at_once(Tables::new(own).occurrences(&shop(), &run))
            .unwrap()
            .unwrap();
        let Some(stepped) = made.answered() else {
            break;
        };
        made_inside += 1;
        assert_eq!(stepped, Ok(()), "at {count}");
        assert!(
            read == before || read == Occurrences::default(),
            "at {count}: {read:?}"
        );
    }
    assert_eq!((before_counted(), made_inside > 1), (2, true));
}

/// Returns how many occurrences the thin workflow's run holds before the step that ends it: its start's `started` and the settlement.
fn before_counted() -> usize {
    let path = database("read-before-the-end");
    let (_, before, _) = before_its_end(&path);
    assert_eq!(before.taken, NonZeroU64::new(1));
    before.recorded.len()
}
