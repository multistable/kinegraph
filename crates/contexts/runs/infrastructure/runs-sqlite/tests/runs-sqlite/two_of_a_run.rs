// SPDX-License-Identifier: Apache-2.0
//! Two calls of the local runner's own port for one run, made at once through two connections to one database, each another call: two recordings, a step and a hand-out made from one record, a settlement and a hand-out of one attempt, a beat and a settlement of one attempt, and a beat and a hand-out of one attempt each end as though they came one after the other. And each read of more than one statement, made while steps are made through another connection, reads the store as it was before the steps or as it is after them, never some of each: a run's occurrences, the live runs, the timers that came, the ready attempts and the limits that came.

use std::fmt::Debug;
use std::fs;
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use at_once::at_once;
use graphs::KindAndVersion;
use kept_live_runs::{KeptLiveRuns, Limit, Limits, Occurrences, ReadyAttempts, StepWrite, Timers};
use kept_runs::KeptRuns;
use kinegraph_runs_sqlite::Tables;
use runs::{MaxJobs, Occurrence, RunId};

use crate::files::{at, connection, database};
use crate::made::shop;
use crate::racing::{inside, raced};
use crate::shared::{PATIENT, folder};
use crate::two_at_once::kept_first;
use crate::walked::{Walking, begin, kit, settled};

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
    let kit = kit();
    let (mut b, start) = begin(&kit.two_waits, "b", at(0));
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
    let kit = kit();
    let (mut a, start) = begin(&kit.both, "a", at(0));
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
    let hand_out = a.hand_out("refund", Some(&kit.worker), at(31)).unwrap().0;
    let step = a.step();

    let answers = raced(
        &path,
        Tables::new,
        move |own: &Tables| said(at_once(own.step(&shop(), &step))),
        move |own: &Tables| said(at_once(own.hand_out(&shop(), &hand_out))),
    );

    let (ok, not_held) = (
        said(Some(Ok::<(), ()>(()))),
        "Some(Err(OtherRecord))".to_owned(),
    );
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
    let kit = kit();
    let (mut a, start) = begin(&kit.thin, "a", at(0));
    let tables = Tables::new(connection(&path, PATIENT));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &a.step())).unwrap().unwrap();
    let key = a.attempt("refund").unwrap().key.clone();
    let hand_out = a.handing(&kit.worker, at(0));
    let (run, settling, no_worker) = (a.run.clone(), key.clone(), kit.no_worker.clone());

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

/// Of a beat and a worker's settlement of one attempt at once, the settlement is recorded, and the beat is taken before it or refused as ended.
///
/// Scenario: a run of the suite's own document, `c`, is started and stepped, and its attempt at `again`, of 300 seconds, is handed out to the worker; while a third connection holds the write lock, one adapter takes a beat of it ten seconds in, and another records the worker's settlement of it a second in, on two threads; then the limits that came by an hour in are read.
///
/// Expected behavior:
/// - the settlement is recorded as the run's occurrence numbered 2;
/// - the beat is taken, or refused as ended;
/// - the attempt is among no limits.
#[test]
fn of_a_beat_and_a_settlement_of_one_attempt_at_once_the_settlement_is_recorded() {
    let path = database("beat-and-settlement");
    let kit = kit();
    let (mut c, start) = begin(&kit.both, "c", at(0));
    let tables = Tables::new(connection(&path, PATIENT));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &c.step())).unwrap().unwrap();
    let (hand_out, record) = c.hand_out("again", Some(&kit.worker), at(0)).unwrap();
    at_once(tables.hand_out(&shop(), &hand_out))
        .unwrap()
        .unwrap();
    c.handed_out(record);
    let key = c.attempt("again").unwrap().key.clone();
    let (run, beating, refunded) = (c.run.clone(), key.clone(), kit.refunded.clone());

    let (beaten, settled) = raced(
        &path,
        Tables::new,
        move |own: &Tables| said(at_once(own.beat(&shop(), &beating, at(10)))),
        move |own: &Tables| {
            said(at_once(own.record_settled(
                &shop(),
                &run,
                &key,
                &refunded,
                at(1),
            )))
        },
    );

    let limits = at_once(tables.limits(at(3600))).unwrap().unwrap();
    let ok = said(Some(Ok::<(), ()>(())));
    assert!(beaten == ok || beaten == "Some(Err(Ended))", "{beaten}");
    let two = said(Some(Ok::<NonZeroU64, ()>(NonZeroU64::new(2).unwrap())));
    let again = c.attempt("again").unwrap().key.clone();
    assert_eq!(
        (
            settled,
            limits.passed.iter().any(|limit| limit.key == again)
        ),
        (two, false)
    );
}

/// Of a beat and the hand-out of one attempt at once, the hand-out is kept, and the beat is refused as unknown before it or taken after it.
///
/// Scenario: a run of the suite's own document, `c`, is started and stepped, which opens its attempt at `again`, of 300 seconds; while a third connection holds the write lock, one adapter hands it out to the worker, and another takes a beat of it ten seconds in, on two threads; then the limits that came by 95 seconds in are read.
///
/// Expected behavior:
/// - the hand-out is kept;
/// - the beat is refused as unknown, and the attempt is lost 90 seconds in, among the limits; or it is taken, and the attempt is lost 100 seconds in, not among them.
#[test]
fn of_a_beat_and_a_hand_out_of_one_attempt_at_once_the_beat_is_unknown_or_after_it() {
    let path = database("beat-and-hand-out");
    let kit = kit();
    let (mut c, start) = begin(&kit.both, "c", at(0));
    let tables = Tables::new(connection(&path, PATIENT));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &c.step())).unwrap().unwrap();
    let (hand_out, _) = c.hand_out("again", Some(&kit.worker), at(0)).unwrap();
    let key = c.attempt("again").unwrap().key.clone();
    let beating = key.clone();

    let (handed, beaten) = raced(
        &path,
        Tables::new,
        move |own: &Tables| said(at_once(own.hand_out(&shop(), &hand_out))),
        move |own: &Tables| said(at_once(own.beat(&shop(), &beating, at(10)))),
    );

    let Limits { passed, next: _ } = at_once(tables.limits(at(95))).unwrap().unwrap();
    let lost = (passed.iter())
        .find(|limit| limit.key == key)
        .map(|limit| limit.first);
    let ok = said(Some(Ok::<(), ()>(())));
    let unknown = beaten == "Some(Err(Unknown))";
    assert!(beaten == ok || unknown, "{beaten}");
    assert_eq!(
        (handed, lost.map(|first| (first.limit, first.at))),
        (ok, unknown.then(|| (Limit::Lost, at(90))))
    );
}

/// A database in which four runs wait for a step each, with those steps: what the reads are read over.
struct Before {
    /// The database, which every connection to it has let go of, so that a copy of its file is the whole of it.
    path: PathBuf,
    /// The steps, in their order: the one that ends `e`, and the first of `w`, `x` and `y`.
    steps: Arc<Vec<StepWrite>>,
    /// The run `e`, which the first of the steps ends.
    ended: RunId,
    /// The kind of the thin workflow's attempts.
    kinds: [KindAndVersion; 1],
}

/// Returns the database that the read of the test `name` is read over, in a folder of its own: `e`, a run of the thin workflow walked to its attempt handed out and its settlement recorded; `w`, a run of two waits, started; `x` and `y`, runs of the thin workflow started at the day's noon and a hundred seconds after it; with the step that takes `e`'s settlement and ends it, and the first step of each of the others, which sets `w`'s two timers, at thirty and sixty seconds, and opens an attempt of `x` and of `y`, each ready from its start.
fn before(name: &str) -> Before {
    let path = database(&format!("{name}-kept"));
    let tables = Tables::new(connection(&path, PATIENT));
    let kit = kit();
    let mut e = settled(&tables, &kit, "e");
    let [mut w, mut x, mut y] = [
        (&kit.two_waits, "w", 0),
        (&kit.thin, "x", 0),
        (&kit.thin, "y", 100),
    ]
    .map(|(walked, run, seconds)| {
        let (walk, start) = begin(walked, run, at(seconds));
        at_once(tables.start(&shop(), &start)).unwrap().unwrap();
        walk
    });
    let steps = vec![e.step(), w.step(), x.step(), y.step()];
    let attempt = x.attempt("refund").unwrap();
    let kinds = [KindAndVersion::of(&attempt.kind, &attempt.version)];
    drop(tables);
    Before {
        path,
        steps: Arc::new(steps),
        ended: e.run.clone(),
        kinds,
    }
}

/// Returns a copy of `before`'s database, in a folder of `name`'s own.
fn copied(before: &Before, name: &str) -> PathBuf {
    let path = folder(name).join("store.db");
    fs::copy(&before.path, &path).unwrap();
    path
}

/// Holds `read` to one state: for each count of the instructions that SQLite runs for it, from 1, over a copy of `before`'s database, it is read through an adapter whose connection, once it has run that count, has another adapter make `before`'s steps; the counts end at the first at which the read is done before the steps are made. Returns what it reads before the steps, what it reads after them, and at how many counts the steps were made during it.
fn one_state<T: PartialEq + Debug>(
    before: &Before,
    name: &str,
    read: impl Fn(&Tables) -> T,
) -> (T, T, usize) {
    let path = copied(before, &format!("{name}-before"));
    let unstepped = read(&Tables::new(connection(&path, PATIENT)));
    let stepped = {
        let tables = Tables::new(connection(&path, PATIENT));
        for step in before.steps.iter() {
            at_once(tables.step(&shop(), step)).unwrap().unwrap();
        }
        read(&tables)
    };
    let mut made_inside = 0;
    for count in 1.. {
        let path = copied(before, &format!("{name}-{count}"));
        let read_during = during(&path, count, &before.steps, &read);
        let Some(read) = read_during else {
            break;
        };
        made_inside += 1;
        assert!(
            read == unstepped || read == stepped,
            "{name} at {count}: {read:?}"
        );
    }
    (unstepped, stepped, made_inside)
}

/// Returns what `read` reads over the database at `path` through an adapter whose connection, once it has run `count` of SQLite's instructions, has another adapter make `steps`, each kept; none where the read was done before the steps were made.
fn during<T>(
    path: &Path,
    count: usize,
    steps: &Arc<Vec<StepWrite>>,
    read: impl Fn(&Tables) -> T,
) -> Option<T> {
    let mut own = connection(path, PATIENT);
    let other = Tables::new(connection(path, PATIENT));
    let steps = Arc::clone(steps);
    let made = inside(&mut own, count, move || {
        (steps.iter())
            .map(|step| at_once(other.step(&shop(), step)))
            .collect::<Option<Vec<_>>>()
    });
    let read = read(&Tables::new(own));
    let kept = made.answered()?;
    assert!(kept.iter().all(Result::is_ok), "at {count}: {kept:?}");
    Some(read)
}

/// A read of a run's occurrences during the step that ends it reads them as they were before it, or as they are after it.
///
/// Scenario: over the database of `before`, `e`'s occurrences are read during the steps, at each count of the instructions that SQLite runs for the read, as `one_state` says.
///
/// Expected behavior:
/// - each read during the steps gives the occurrences as they were before them, two with one taken, or as they are after them, none;
/// - the steps are made during the read at more than one count.
#[test]
fn a_run_s_occurrences_read_during_a_step_are_read_before_it_or_after_it() {
    let before = before("occurrences");
    let run = before.ended.clone();
    let (unstepped, stepped, made_inside) = one_state(&before, "occurrences", |tables| {
        at_once(tables.occurrences(&shop(), &run)).unwrap().unwrap()
    });
    assert_eq!(
        (
            unstepped.recorded.len(),
            unstepped.taken.map(NonZeroU64::get)
        ),
        (2, Some(1))
    );
    assert_eq!((stepped, made_inside > 1), (Occurrences::default(), true));
}

/// A read of the live runs during steps reads them as they were before the steps, or as they are after them.
///
/// Scenario: over the database of `before`, the live runs are read during the steps, at each count of the instructions that SQLite runs for the read, as `one_state` says.
///
/// Expected behavior:
/// - each read during the steps gives the live runs as they were before them, `e` among them having taken one occurrence and the others none, or as they are after them, `w`, `x` and `y` each having taken one;
/// - the steps are made during the read at more than one count.
#[test]
fn the_live_runs_read_during_steps_are_read_before_them_or_after_them() {
    let before = before("live");
    let (unstepped, stepped, made_inside) = one_state(&before, "live", |tables| {
        at_once(tables.live()).unwrap().unwrap()
    });
    let taken = |runs: &[kept_live_runs::LiveRun]| {
        (runs.iter())
            .map(|run| (run.run.0.clone(), run.taken.map(NonZeroU64::get)))
            .collect::<Vec<_>>()
    };
    let named = |run: &str, taken: Option<u64>| (run.to_owned(), taken);
    assert_eq!(
        (taken(&unstepped), taken(&stepped), made_inside > 1),
        (
            vec![
                named("e", Some(1)),
                named("w", None),
                named("x", None),
                named("y", None)
            ],
            vec![
                named("w", Some(1)),
                named("x", Some(1)),
                named("y", Some(1))
            ],
            true
        )
    );
}

/// A read of the timers during steps reads those that came, and the next, as they were before the steps, or as they are after them.
///
/// Scenario: over the database of `before`, the timers that came by forty-five seconds past noon are read during the steps, at each count of the instructions that SQLite runs for the read, as `one_state` says.
///
/// Expected behavior:
/// - each read during the steps gives the timers as they were before them, none and no next, or as they are after them, `w`'s first, with its second next;
/// - the steps are made during the read at more than one count.
#[test]
fn the_timers_read_during_steps_are_read_before_them_or_after_them() {
    let before = before("timers");
    let (unstepped, stepped, made_inside) = one_state(&before, "timers", |tables| {
        at_once(tables.timers(at(45))).unwrap().unwrap()
    });
    assert_eq!(
        (unstepped, stepped.came.len(), stepped.next, made_inside > 1),
        (Timers::default(), 1, Some(at(60)), true)
    );
}

/// A read of the ready attempts during steps reads those that are ready, and the next ready instant, as they were before the steps, or as they are after them.
///
/// Scenario: over the database of `before`, the attempts of the thin workflow's kind ready by fifty seconds past noon are read during the steps, at each count of the instructions that SQLite runs for the read, as `one_state` says.
///
/// Expected behavior:
/// - each read during the steps gives the ready attempts as they were before them, none and no next, or as they are after them, `x`'s, with `y`'s ready instant next;
/// - the steps are made during the read at more than one count.
#[test]
fn the_ready_attempts_read_during_steps_are_read_before_them_or_after_them() {
    let before = before("ready");
    let kinds = before.kinds.clone();
    let (unstepped, stepped, made_inside) = one_state(&before, "ready", |tables| {
        at_once(tables.ready_attempts(&shop(), &kinds, at(50), MaxJobs::MOST))
            .unwrap()
            .unwrap()
    });
    let runs = (stepped.attempts.iter())
        .map(|ready| ready.run.0.clone())
        .collect::<Vec<_>>();
    assert_eq!(
        (unstepped, runs, stepped.next, made_inside > 1),
        (
            ReadyAttempts::default(),
            vec!["x".to_owned()],
            Some(at(100)),
            true
        )
    );
}

/// A read of the limits during steps reads those that came, and the next, as they were before the steps, or as they are after them.
///
/// Scenario: over the database of `before`, the limits that came by a hundred seconds past noon are read during the steps, at each count of the instructions that SQLite runs for the read, as `one_state` says.
///
/// Expected behavior:
/// - each read during the steps gives the limits as they were before them, none and no next, since `e`'s attempt was settled, or as they are after them, `x`'s wait, with `y`'s next;
/// - the steps are made during the read at more than one count.
#[test]
fn the_limits_read_during_steps_are_read_before_them_or_after_them() {
    let before = before("limits");
    let (unstepped, stepped, made_inside) = one_state(&before, "limits", |tables| {
        at_once(tables.limits(at(100))).unwrap().unwrap()
    });
    let runs = (stepped.passed.iter())
        .map(|limit| (limit.run.0.clone(), limit.first.limit))
        .collect::<Vec<_>>();
    assert_eq!(
        (unstepped, runs, stepped.next, made_inside > 1),
        (
            Limits::default(),
            vec![("x".to_owned(), Limit::Wait)],
            Some(at(160)),
            true
        )
    );
}
