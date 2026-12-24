// SPDX-License-Identifier: Apache-2.0
//! Each write of the local runner's own port is kept whole or not at all: stopped by SQLite at any of its steps, it answers that it is unavailable and leaves every table as it was; and each read that SQLite stops answers so too.

use std::fmt::Debug;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use at_once::at_once;
use kept_live_runs::{
    KeptLiveRuns, NotFired, NotHandedOut, NotRead, NotSettled, NotStepped, Timers,
};
use kept_runs::KeptRuns;
use kinegraph_runs_sqlite::Tables;
use runs::{Instant, MaxJobs, Occurrence};

use crate::files::{connection, database};
use crate::made::shop;
use crate::shared::PATIENT;
use crate::walked::Walk;

/// Returns every row of every table of the database at `path`, each table's rows in the order of their columns, written as SQLite gives each value.
pub(crate) fn every_row(path: &Path) -> Vec<(String, Vec<String>)> {
    let connection = connection(path, PATIENT);
    let mut tables = connection
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY name")
        .unwrap();
    let tables: Vec<String> = tables
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    (tables.into_iter())
        .map(|table| {
            let mut rows = connection
                .prepare(&format!("SELECT * FROM {table} ORDER BY 1, 2, 3"))
                .unwrap();
            let columns = rows.column_count();
            let rows = rows
                .query_map([], |row| {
                    let values =
                        (0..columns).map(|column| Ok(format!("{:?}", row.get_ref(column)?)));
                    values.collect::<Result<Vec<_>, sqlite::Error>>()
                })
                .unwrap()
                .map(|row| row.unwrap().join(" "))
                .collect();
            (table, rows)
        })
        .collect()
}

/// Makes `call` over an adapter of a connection of its own to the database at `path`, which SQLite stops at its first step, then at its second, and so on, until the call is made whole; holds that each that SQLite stopped answered `unavailable` and left every table as it was; and returns the answer of the call made whole.
///
/// SQLite asks the progress handler once more as a commit's step returns, after the commit is made, so a stop asked for then would answer a commit that was made as interrupted, which no stop of the call itself does: that one ask, the first after SQLite's commit hook, is let pass, and every other may stop the call.
fn stopped_at_each_step<T: PartialEq + Debug>(
    path: &Path,
    call: impl Fn(&Tables) -> T,
    unavailable: &T,
) -> T {
    let before = every_row(path);
    let mut at = 0;
    loop {
        at += 1;
        let mut own = connection(path, PATIENT);
        let committed = Arc::new(AtomicBool::new(false));
        let told = Arc::clone(&committed);
        own.commit_hook(Some(move || {
            told.store(true, Ordering::SeqCst);
            false
        }))
        .unwrap();
        let steps = AtomicUsize::new(0);
        own.progress_handler(
            1,
            Some(move || {
                let returning = committed.swap(false, Ordering::SeqCst);
                !returning && steps.fetch_add(1, Ordering::SeqCst) + 1 == at
            }),
        )
        .unwrap();
        let answer = call(&Tables::new(own));
        if answer != *unavailable {
            return answer;
        }
        assert_eq!(every_row(path), before, "stopped at its step {at}");
    }
}

/// Returns the instant `seconds` past noon on 24 December 2026.
fn at(seconds: u64) -> Instant {
    let noon: Instant = "2026-12-24T12:00:00Z".parse().unwrap();
    noon.later_by(std::time::Duration::from_secs(seconds))
}

/// A step, a hand-out, a settlement's recording, the step that takes it and ends the run, and a timer's firing, each stopped at any of its steps, keeps nothing; and each is then made whole.
///
/// Scenario: on a database in a file, a run of the thin workflow, `a`, is started; its first step, the hand-out of its attempt, the recording of its settlement, and the step that takes the settlement and ends the run are each made through an adapter whose connection SQLite stops at its first step, then at its second, and so on, until the call is made whole. A run of two waits, `b`, is started and stepped, and the firing of its first timer is made so too.
///
/// Expected behavior:
/// - each call that SQLite stopped answers that it is unavailable, and every table holds what it held before it;
/// - each is then made whole: the steps and the hand-out are kept, and the settlement and the firing are each numbered 2.
#[test]
fn each_write_stopped_at_any_of_its_steps_keeps_nothing() {
    let path = database("stopped");
    let tables = Tables::new(connection(&path, PATIENT));
    let (mut a, start) = Walk::start("thin_big", "a", at(0));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    let unstepped = Some(Err(NotStepped::Unavailable));

    let first = a.step();
    let stepped = stopped_at_each_step(&path, |own| at_once(own.step(&shop(), &first)), &unstepped);
    let hand_out = a.hand_out(at(0));
    let handed = stopped_at_each_step(
        &path,
        |own| at_once(own.hand_out(&shop(), &hand_out)),
        &Some(Err(NotHandedOut::Unavailable)),
    );
    let (key, settlement) = (a.attempt().key.clone(), a.settlement("refund"));
    let settled = stopped_at_each_step(
        &path,
        |own| at_once(own.record_settled(&shop(), &a.run, &key, &settlement, at(1))),
        &Some(Err(NotSettled::Unavailable)),
    );
    a.recorded(Occurrence::AttemptSettled { key, settlement }, at(1));
    let last = a.step();
    let ended = stopped_at_each_step(&path, |own| at_once(own.step(&shop(), &last)), &unstepped);
    let (mut b, start) = Walk::start("two_waits", "b", at(0));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &b.step())).unwrap().unwrap();
    let Some(Ok(Timers { came, next: _ })) = at_once(tables.timers(at(3600))) else {
        panic!("the timers of `b` are not read");
    };
    let fired = stopped_at_each_step(
        &path,
        |own| at_once(own.record_fired(&shop(), &b.run, &came[0].key, at(30))),
        &Some(Err(NotFired::Unavailable)),
    );

    let two = std::num::NonZeroU64::new(2).unwrap();
    assert_eq!(
        (stepped, handed, settled, ended, fired),
        (
            Some(Ok(())),
            Some(Ok(())),
            Some(Ok(two)),
            Some(Ok(())),
            Some(Ok(two))
        )
    );
}

/// Each read that SQLite interrupts answers that it is unavailable.
///
/// Scenario: on a database in which a run of the thin workflow, `a`, was started and stepped, an adapter is given a connection whose progress handler asks SQLite to interrupt each statement at its first step; it is asked the live runs, `a`'s occurrences, the timers, the ready attempts and `a`'s attempt.
///
/// Expected behavior:
/// - each answers that it is unavailable.
#[test]
fn each_read_that_sqlite_interrupts_is_unavailable() {
    let path = database("interrupted-reads");
    let (mut a, start) = Walk::start("thin_big", "a", at(0));
    let tables = Tables::new(connection(&path, PATIENT));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &a.step())).unwrap().unwrap();
    let mut own = connection(&path, PATIENT);
    own.progress_handler(1, Some(|| true)).unwrap();
    let own = Tables::new(own);
    let attempt = a.attempt();
    let kinds = [graphs::KindAndVersion::of(&attempt.kind, &attempt.version)];

    assert_eq!(
        (
            at_once(own.live()).unwrap().err(),
            at_once(own.occurrences(&shop(), &a.run)).unwrap().err(),
            at_once(own.timers(at(0))).unwrap().err(),
            at_once(own.ready_attempts(&shop(), &kinds, at(0), MaxJobs::MOST))
                .unwrap()
                .err(),
            at_once(own.attempt(&shop(), &attempt.key)).unwrap().err(),
        ),
        (
            Some(NotRead::Unavailable),
            Some(NotRead::Unavailable),
            Some(NotRead::Unavailable),
            Some(NotRead::Unavailable),
            Some(NotRead::Unavailable),
        )
    );
}
