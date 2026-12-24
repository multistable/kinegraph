// SPDX-License-Identifier: Apache-2.0
//! A run's end, by a step of the local runner's own port or by a write of the port that keeps the runs, leaves in the tables nothing that the run went on from: no occurrence but the start's `started`, no timer, no progress, and its attempts' keys and marks with no text; and it leaves every other run's rows as they were.

use std::path::Path;

use at_once::at_once;
use kept_live_runs::KeptLiveRuns;
use kept_live_runs::walking::{Made, Walk};
use kept_runs::KeptRuns;
use kinegraph_runs_sqlite::Tables;
use runs::Occurrence;

use crate::files::{at, connection, database};
use crate::made::shop;
use crate::shared::PATIENT;
use crate::walked::{Walking, begin, made};

/// What the tables hold of a run beyond its record: how many occurrences beside the start's `started`, timers and progress rows; each attempt's key, whether it holds a text, and its ended mark; and the run's own ended mark.
type Rows = (i64, i64, i64, Vec<(String, bool, i64)>, i64);

/// Returns what the tables of the database at `path` hold of the run `run` in `shop`, beyond its record.
fn rows_of(path: &Path, run: &str) -> Rows {
    let connection = connection(path, PATIENT);
    let count = |table: &str| -> i64 {
        connection
            .query_row(
                &format!("SELECT count(*) FROM {table} WHERE space = 'shop' AND run = ?1"),
                [run],
                |row| row.get(0),
            )
            .unwrap()
    };
    let mut attempts = connection
        .prepare(
            "SELECT key, attempt IS NOT NULL, ended FROM runs_attempts \
             WHERE space = 'shop' AND run = ?1 ORDER BY key",
        )
        .unwrap();
    let attempts = attempts
        .query_map([run], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let ended = connection
        .query_row(
            "SELECT ended FROM runs_records WHERE space = 'shop' AND run = ?1",
            [run],
            |row| row.get(0),
        )
        .unwrap();
    (
        count("runs_occurrences"),
        count("runs_timers"),
        count("runs_progress"),
        attempts,
        ended,
    )
}

/// Walks the run `run` of the thin workflow in `tables` to its one attempt settled, handed out and recorded, not yet taken; returns the walk.
fn settled<'a>(tables: &Tables, made: &'a Made, run: &str) -> Walk<'a> {
    let (mut walk, start) = begin(&made.thin, run, at(0));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &walk.step()))
        .unwrap()
        .unwrap();
    let hand_out = walk.handing(at(0));
    at_once(tables.hand_out(&shop(), &hand_out))
        .unwrap()
        .unwrap();
    let key = walk.attempt("refund").unwrap().key.clone();
    let settlement = made.refunded.clone();
    at_once(tables.record_settled(&shop(), &walk.run, &key, &settlement, at(1)))
        .unwrap()
        .unwrap();
    walk.recorded(Occurrence::AttemptSettled { key, settlement }, at(1));
    walk
}

/// Keeps the run `live` of the suite's own document in `tables`: started and stepped once, which opens two attempts and sets a timer, with its attempt at `refund` handed out and its settlement recorded; returns what the tables of the database at `path` hold of it.
fn kept_live(path: &Path, tables: &Tables, made: &Made) -> Rows {
    let (mut walk, start) = begin(&made.both, "live", at(0));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &walk.step()))
        .unwrap()
        .unwrap();
    at_once(tables.hand_out(&shop(), &walk.handing(at(0))))
        .unwrap()
        .unwrap();
    let key = walk.attempt("refund").unwrap().key.clone();
    at_once(tables.record_settled(&shop(), &walk.run, &key, &made.refunded, at(1)))
        .unwrap()
        .unwrap();
    rows_of(path, "live")
}

/// A run that a step ends, and one that a write of the port that keeps the runs ends at the same point, leave the same rows: their attempt's key and marks, with no text, and nothing else that the run went on from.
///
/// Scenario: two runs of the thin workflow, `a` and `b`, are each walked to their one attempt handed out and its settlement recorded; a run of the suite's own document, `live`, is stepped once, which opens two attempts and sets a timer, and one attempt's settlement is recorded. Then `a`'s step that takes the settlement ends it, and a write of the port that keeps the runs, past `b`'s record, ends `b`. The tables are read through a connection of their own.
///
/// Expected behavior:
/// - each holds no occurrence but its start's `started`, no timer and no progress, and one attempt, with no text, marked ended, its run marked ended;
/// - the two hold the same rows;
/// - `live` holds every row that it held before the two ended.
#[test]
fn a_run_that_a_step_ends_and_one_that_a_write_ends_leave_the_same_rows() {
    let path = database("ended-by-both");
    let tables = Tables::new(connection(&path, PATIENT));
    let made = made();
    let mut a = settled(&tables, &made, "a");
    let b = settled(&tables, &made, "b");
    let live = kept_live(&path, &tables, &made);

    at_once(tables.step(&shop(), &a.step())).unwrap().unwrap();
    let ended = at_once(tables.write(&shop(), &b.run, &b.ending())).unwrap();

    let rows = |walk: &Walk| {
        let key = walk.attempt("refund").unwrap().key.0.clone();
        (0, 0, 0, vec![(key, false, 1)], 1)
    };
    assert_eq!(
        (ended, rows_of(&path, "a"), rows_of(&path, "b")),
        (Ok(()), rows(&a), rows(&b))
    );
    assert_eq!((live.0, live.1, live.2, live.3.len()), (1, 1, 1, 2));
    assert_eq!(rows_of(&path, "live"), live);
}

/// A write of the port that keeps the runs that ends a run holding a waiting attempt, or timers, clears them as a step's end would.
///
/// Scenario: a run of the thin workflow, `c`, is stepped once, which opens its attempt, waiting; a run of two waits, `d`, is stepped once, which sets its two timers; a run of the suite's own document, `live`, is stepped once, which opens two attempts and sets a timer, and one attempt's settlement is recorded. A write of the port that keeps the runs, past each one's record, ends `c` and `d`. The tables are read through a connection of their own, and the adapter is asked what is ready, which timers came, and `c`'s attempt.
///
/// Expected behavior:
/// - `c` holds its attempt's key, not ended, with no text, and nothing else that it went on from; `d` holds nothing that it went on from;
/// - `live` holds every row that it held before the two ended;
/// - of `c` and `d`, no attempt is ready and no timer comes, before `live`'s timer is due or an hour later; and `c`'s attempt is kept with its marks and no text.
#[test]
fn a_write_that_ends_a_run_clears_its_waiting_attempt_and_its_timers() {
    let path = database("ended-by-a-write");
    let tables = Tables::new(connection(&path, PATIENT));
    let made = made();
    let (mut c, start) = begin(&made.thin, "c", at(0));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &c.step())).unwrap().unwrap();
    let (mut d, start) = begin(&made.two_waits, "d", at(0));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &d.step())).unwrap().unwrap();
    let before = rows_of(&path, "d").1;
    let live = kept_live(&path, &tables, &made);

    for walk in [&c, &d] {
        let ended = at_once(tables.write(&shop(), &walk.run, &walk.ending()));
        assert_eq!(ended, Some(Ok(())));
    }

    let attempt = c.attempt("refund").unwrap();
    let key = attempt.key.clone();
    let kinds = [graphs::KindAndVersion::of(&attempt.kind, &attempt.version)];
    let ours = |run: &runs::RunId| *run == c.run || *run == d.run;
    let ready = at_once(tables.ready_attempts(&shop(), &kinds, at(0), runs::MaxJobs::MOST))
        .unwrap()
        .unwrap();
    let came = |until| {
        let timers = at_once(tables.timers(until)).unwrap().unwrap();
        (timers.came.into_iter())
            .filter(|timer| ours(&timer.run))
            .count()
    };
    let read = (
        (ready.attempts.iter())
            .filter(|ready| ours(&ready.run))
            .count(),
        came(at(29)),
        came(at(3600)),
        at_once(tables.attempt(&shop(), &key)).unwrap().unwrap(),
    );
    assert_eq!(
        (before, rows_of(&path, "c"), rows_of(&path, "d")),
        (
            2,
            (0, 0, 0, vec![(key.0.clone(), false, 0)], 1),
            (0, 0, 0, vec![], 1)
        )
    );
    assert_eq!(rows_of(&path, "live"), live);
    assert_eq!(
        read,
        (
            0,
            0,
            0,
            Some(kept_live_runs::KeptAttempt {
                run: c.run.clone(),
                handed_out_at: None,
                ended: false,
                attempt: None,
            }),
        )
    );
}
