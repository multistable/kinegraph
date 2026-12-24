// SPDX-License-Identifier: Apache-2.0
//! A run's end, by a step of the local runner's own port or by a write of the port that keeps the runs, leaves in the tables nothing that the run went on from: no occurrence but the start's `started`, no timer, no progress, and its attempts' keys and marks with no text.

use std::path::Path;

use at_once::at_once;
use kept_live_runs::KeptLiveRuns;
use kept_runs::KeptRuns;
use kinegraph_runs_sqlite::Tables;
use runs::{Instant, Occurrence};

use crate::files::{connection, database};
use crate::made::shop;
use crate::shared::PATIENT;
use crate::walked::Walk;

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

/// Returns the instant `seconds` past noon on 24 December 2026.
fn at(seconds: u64) -> Instant {
    let noon: Instant = "2026-12-24T12:00:00Z".parse().unwrap();
    noon.later_by(std::time::Duration::from_secs(seconds))
}

/// Walks the run `run` of the thin workflow in `tables` to its one attempt settled, handed out and recorded, not yet taken; returns the walk.
fn settled(tables: &Tables, run: &str) -> Walk {
    let (mut walk, start) = Walk::start("thin_big", run, at(0));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &walk.step()))
        .unwrap()
        .unwrap();
    let hand_out = walk.hand_out(at(0));
    at_once(tables.hand_out(&shop(), &hand_out))
        .unwrap()
        .unwrap();
    let (key, settlement) = (walk.attempt().key.clone(), walk.settlement("refund"));
    at_once(tables.record_settled(&shop(), &walk.run, &key, &settlement, at(1)))
        .unwrap()
        .unwrap();
    walk.recorded(Occurrence::AttemptSettled { key, settlement }, at(1));
    walk
}

/// A run that a step ends, and one that a write of the port that keeps the runs ends at the same point, leave the same rows: their attempt's key and marks, with no text, and nothing else that the run went on from.
///
/// Scenario: two runs of the thin workflow, `a` and `b`, are each walked to their one attempt handed out and its settlement recorded; then `a`'s step that takes the settlement ends it, and a write of the port that keeps the runs, past `b`'s record, ends `b`. The tables are read through a connection of their own.
///
/// Expected behavior:
/// - each holds no occurrence but its start's `started`, no timer and no progress, and one attempt, with no text, marked ended, its run marked ended;
/// - the two hold the same rows.
#[test]
fn a_run_that_a_step_ends_and_one_that_a_write_ends_leave_the_same_rows() {
    let path = database("ended-by-both");
    let tables = Tables::new(connection(&path, PATIENT));
    let mut a = settled(&tables, "a");
    let b = settled(&tables, "b");

    at_once(tables.step(&shop(), &a.step())).unwrap().unwrap();
    let ended = at_once(tables.write(&shop(), &b.run, &b.ending())).unwrap();

    let rows = |walk: &Walk| (0, 0, 0, vec![(walk.attempt().key.0.clone(), false, 1)], 1);
    assert_eq!(
        (ended, rows_of(&path, "a"), rows_of(&path, "b")),
        (Ok(()), rows(&a), rows(&b))
    );
}

/// A write of the port that keeps the runs that ends a run holding a waiting attempt, or timers, clears them as a step's end would.
///
/// Scenario: a run of the thin workflow, `c`, is stepped once, which opens its attempt, waiting; a run of two waits, `d`, is stepped once, which sets its two timers. A write of the port that keeps the runs, past each one's record, ends each. The tables are read through a connection of their own, and the adapter is asked what is ready, which timers came, and `c`'s attempt.
///
/// Expected behavior:
/// - `c` holds its attempt's key, not ended, with no text, and nothing else that it went on from; `d` holds nothing that it went on from;
/// - no attempt is ready and none is next, no timer came and none is next, and `c`'s attempt is kept with its marks and no text.
#[test]
fn a_write_that_ends_a_run_clears_its_waiting_attempt_and_its_timers() {
    let path = database("ended-by-a-write");
    let tables = Tables::new(connection(&path, PATIENT));
    let (mut c, start) = Walk::start("thin_big", "c", at(0));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &c.step())).unwrap().unwrap();
    let (mut d, start) = Walk::start("two_waits", "d", at(0));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &d.step())).unwrap().unwrap();
    let before = rows_of(&path, "d").1;

    for walk in [&c, &d] {
        let ended = at_once(tables.write(&shop(), &walk.run, &walk.ending()));
        assert_eq!(ended, Some(Ok(())));
    }

    let key = c.attempt().key.clone();
    let kinds = [graphs::KindAndVersion::of(
        &c.attempt().kind,
        &c.attempt().version,
    )];
    let later = at(3600);
    let read = (
        at_once(tables.ready_attempts(&shop(), &kinds, at(0), runs::MaxJobs::MOST))
            .unwrap()
            .unwrap(),
        at_once(tables.timers(at(0))).unwrap().unwrap(),
        at_once(tables.timers(later)).unwrap().unwrap(),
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
    assert_eq!(
        read,
        (
            kept_live_runs::ReadyAttempts::default(),
            kept_live_runs::Timers::default(),
            kept_live_runs::Timers::default(),
            Some(kept_live_runs::KeptAttempt {
                run: c.run.clone(),
                handed_out_at: None,
                ended: false,
                attempt: None,
            }),
        )
    );
}
