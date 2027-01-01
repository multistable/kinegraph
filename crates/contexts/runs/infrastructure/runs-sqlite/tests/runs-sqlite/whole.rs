// SPDX-License-Identifier: Apache-2.0
//! Each write of the local runner's own port is kept whole or not at all: stopped by SQLite at any of the instructions that SQLite runs for it, it answers that it is unavailable and leaves every table as it was; and each read that SQLite stops at any of its instructions answers so too, and gives nothing of what it read.

use std::fmt::Debug;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use at_once::at_once;
use kept_live_runs::{
    KeptLiveRuns, Limits, NotBeaten, NotFired, NotHandedOut, NotRead, NotRecorded, NotSettled,
    NotStepped, Timers,
};
use kept_runs::KeptRuns;
use kinegraph_runs_sqlite::Tables;
use runs::{MaxJobs, Occurrence};

use crate::files::{connection, database};
use crate::made::shop;
use crate::shared::PATIENT;
use crate::walked::{Walking, at, begin, kit, told};

/// Returns every row of every table of the database at `path`, each written as SQLite gives each value, its columns in their order, and each table's rows in the order of those texts.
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
                .prepare(&format!("SELECT * FROM {table}"))
                .unwrap();
            let columns = rows.column_count();
            let mut rows: Vec<String> = rows
                .query_map([], |row| {
                    let values =
                        (0..columns).map(|column| Ok(format!("{:?}", row.get_ref(column)?)));
                    values.collect::<Result<Vec<_>, sqlite::Error>>()
                })
                .unwrap()
                .map(|row| row.unwrap().join(" "))
                .collect();
            rows.sort_unstable();
            (table, rows)
        })
        .collect()
}

/// Makes `call` over an adapter of a connection of its own to the database at `path`, which SQLite stops at the first instruction that it runs for the call, then at the second, and so on, until the call is made whole; holds that each that SQLite stopped answered `unavailable` and left every table as it was; and returns the answer of the call made whole. A call that answers `unavailable` and that nothing stopped, such as one that a table refuses, would answer so at every instruction, so it fails the test, which says the first instruction at which no stop came.
///
/// SQLite asks the progress handler once more as a commit's statement returns, after the commit is made, so a stop asked for then would answer a commit that was made as interrupted, which no stop of the call itself does: that one ask, the first after SQLite's commit hook, is let pass, and every other may stop the call.
pub(crate) fn stopped_at_each_instruction<T: PartialEq + Debug>(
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
        let instructions = AtomicUsize::new(0);
        let stopped = Arc::new(AtomicBool::new(false));
        let stopping = Arc::clone(&stopped);
        own.progress_handler(
            1,
            Some(move || {
                let returning = committed.swap(false, Ordering::SeqCst);
                let stops = !returning && instructions.fetch_add(1, Ordering::SeqCst) + 1 == at;
                stopping.fetch_or(stops, Ordering::SeqCst);
                stops
            }),
        )
        .unwrap();
        let answer = call(&Tables::new(own));
        if answer != *unavailable {
            return answer;
        }
        assert!(
            stopped.load(Ordering::SeqCst),
            "unavailable with no stop at its instruction {at}"
        );
        assert_eq!(every_row(path), before, "stopped at its instruction {at}");
    }
}

/// A step, a step that sets timers, a hand-out, a settlement's recording, the step that takes it and ends the run, a timer's firing and a beat, each stopped at any of the instructions that SQLite runs for it, keeps nothing; and each is then made whole.
///
/// Scenario: on a database in a file, a run of the thin workflow, `a`, is started; its first step, the hand-out of its attempt, the recording of its settlement, and the step that takes the settlement and ends the run are each made through an adapter whose connection SQLite stops at the first instruction that it runs for the call, then at the second, and so on, until the call is made whole. A run of two waits, `b`, is started; its first step, which sets its two timers, and the firing of its first timer are made so too. A run of the suite's own document, `c`, is started and stepped, and its attempt at `again`, of 300 seconds, is handed out to the worker; a beat of it ten seconds in is made so too, and the limits that came 99 seconds in are read.
///
/// Expected behavior:
/// - each call that SQLite stopped answers that it is unavailable, and every table holds what it held before it;
/// - each is then made whole: the steps and the hand-out are kept, the settlement and the firing are each numbered 2, `b` holds its two timers until the first fires, and the beat is kept, so that `again` is lost 100 seconds in and is not among the limits that came 99 seconds in.
#[test]
fn each_write_stopped_at_any_of_its_instructions_keeps_nothing() {
    let path = database("stopped");
    let tables = Tables::new(connection(&path, PATIENT));
    let kit = kit();
    let (mut a, start) = begin(&kit.thin, "a", at(0));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    let unstepped = Some(Err(NotStepped::Unavailable));

    let first = a.step();
    let stepped =
        stopped_at_each_instruction(&path, |own| at_once(own.step(&shop(), &first)), &unstepped);
    let hand_out = a.handing(&kit.worker, at(0));
    let handed = stopped_at_each_instruction(
        &path,
        |own| at_once(own.hand_out(&shop(), &hand_out)),
        &Some(Err(NotHandedOut::Unavailable)),
    );
    let key = a.attempt("refund").unwrap().key.clone();
    let settlement = kit.refunded.clone();
    let settled = stopped_at_each_instruction(
        &path,
        |own| at_once(own.record_settled(&shop(), &a.run, &key, &settlement, at(1))),
        &Some(Err(NotSettled::Unavailable)),
    );
    a.recorded(Occurrence::AttemptSettled { key, settlement }, at(1));
    let last = a.step();
    let ended =
        stopped_at_each_instruction(&path, |own| at_once(own.step(&shop(), &last)), &unstepped);
    let (mut b, start) = begin(&kit.two_waits, "b", at(0));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    let setting = b.step();
    let set = stopped_at_each_instruction(
        &path,
        |own| at_once(own.step(&shop(), &setting)),
        &unstepped,
    );
    let Some(Ok(Timers { came, next: _ })) = at_once(tables.timers(at(3600))) else {
        panic!("the timers of `b` are not read");
    };
    let fired = stopped_at_each_instruction(
        &path,
        |own| at_once(own.record_fired(&shop(), &b.run, &came[0].key, at(30))),
        &Some(Err(NotFired::Unavailable)),
    );
    let (mut c, start) = begin(&kit.both, "c", at(0));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &c.step())).unwrap().unwrap();
    let (hand_out, record) = c.hand_out("again", Some(&kit.worker), at(0)).unwrap();
    at_once(tables.hand_out(&shop(), &hand_out))
        .unwrap()
        .unwrap();
    c.handed_out(record);
    let again = c.attempt("again").unwrap().key.clone();
    let beaten = stopped_at_each_instruction(
        &path,
        |own| at_once(own.beat(&shop(), &again, at(10))),
        &Some(Err(NotBeaten::Unavailable)),
    );
    let Some(Ok(Limits { passed, next: _ })) = at_once(tables.limits(at(99))) else {
        panic!("the limits are not read");
    };

    let two = std::num::NonZeroU64::new(2).unwrap();
    assert_eq!(
        (
            (stepped, handed, settled, ended, set, came.len(), fired),
            (beaten, passed.iter().any(|limit| limit.key == again))
        ),
        (
            (
                Some(Ok(())),
                Some(Ok(())),
                Some(Ok(two)),
                Some(Ok(())),
                Some(Ok(())),
                2,
                Some(Ok(two))
            ),
            (Some(Ok(())), false)
        )
    );
}

/// A message's recording, stopped at any of the instructions that SQLite runs for it, keeps nothing, and is then made whole.
///
/// Scenario: on a database in a file, a run of the thin workflow is started and stepped. The recording of a message sent to it is made through an adapter whose connection SQLite stops at the first instruction that it runs for the call, then at the second, and so on, until the call is made whole; and the run's occurrences are read.
///
/// Expected behavior:
/// - each call that SQLite stopped answers that it is unavailable, and every table holds what it held before it;
/// - it is then made whole: the message is the run's occurrence numbered 2, not taken, and there is no third.
#[test]
fn a_message_stopped_at_any_of_its_instructions_is_not_recorded() {
    let path = database("stopped-message");
    let tables = Tables::new(connection(&path, PATIENT));
    let kit = kit();
    let (mut e, start) = begin(&kit.thin, "e", at(0));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &e.step())).unwrap().unwrap();
    let message = told("m1");

    let recorded = stopped_at_each_instruction(
        &path,
        |own| at_once(own.record_message(&shop(), &e.run, &message, at(1))),
        &Some(Err(NotRecorded::Unavailable)),
    );

    assert_eq!(recorded, Some(Ok(std::num::NonZeroU64::new(2).unwrap())));
    e.recorded(Occurrence::Message(message), at(1));
    let kept = at_once(tables.occurrences(&shop(), &e.run)).unwrap();
    assert_eq!(kept, Ok(e.occurrences()));
}

/// A step that settles the attempts at the work of two mounted processes, stopped at any of the instructions that SQLite runs for it, keeps neither what it took nor either settlement, and is then made whole.
///
/// Scenario: on a database in a file, a run of the suite's document of two mounted processes after a wait is started and stepped, and its wait's timer fires. The step that takes the firing, which asks for the mounted work, is made through an adapter whose connection SQLite stops at the first instruction that it runs for the call, then at the second, and so on, until the call is made whole; and the run's occurrences are read.
///
/// Expected behavior:
/// - each call that SQLite stopped answers that it is unavailable, and every table holds what it held before it;
/// - it is then made whole: of the run's occurrences the two settlements alone, numbered 3 and 4, are recorded and not taken, after the firing, numbered 2.
#[test]
fn a_step_that_settles_a_mounted_attempt_keeps_nothing_where_it_is_stopped() {
    let path = database("stopped-no-runner");
    let tables = Tables::new(connection(&path, PATIENT));
    let kit = kit();
    let (mut d, start) = begin(&kit.packing, "d", at(0));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &d.step())).unwrap().unwrap();
    let key = d.timer("pause");
    at_once(tables.record_fired(&shop(), &d.run, &key, at(30)))
        .unwrap()
        .unwrap();
    d.recorded(Occurrence::TimerFired { key }, at(30));

    let settling = d.step();
    let made = stopped_at_each_instruction(
        &path,
        |own| at_once(own.step(&shop(), &settling)),
        &Some(Err(NotStepped::Unavailable)),
    );
    let kept = at_once(tables.occurrences(&shop(), &d.run))
        .unwrap()
        .unwrap();

    let numbers: Vec<u64> = (kept.recorded.iter())
        .map(|recorded| recorded.number.get())
        .collect();
    assert_eq!((made, numbers), (Some(Ok(())), vec![1, 2, 3, 4]));
    assert_eq!(kept.taken.map(std::num::NonZeroU64::get), Some(2));
    assert_eq!(kept, d.occurrences());
}

/// Each read, stopped by SQLite at any of the instructions that SQLite runs for it, answers that it is unavailable, and once it is not stopped gives what it gives unstopped.
///
/// Scenario: on a database in a file, a run of the suite's own document, `a`, is started and stepped, which opens two attempts, ready, and sets a timer, and the settlement of one attempt is recorded. Each read is asked unstopped: the live runs, `a`'s occurrences, the timers, the ready attempts, `a`'s attempt and the limits. Then each is asked again through an adapter whose connection SQLite stops at the first instruction that it runs for the read, then at the second, and so on, until it is not answered as unavailable.
///
/// Expected behavior:
/// - each read that SQLite stopped answers that it is unavailable;
/// - each then gives what it gave unstopped.
#[test]
fn each_read_that_sqlite_interrupts_is_unavailable() {
    let path = database("stopped-reads");
    let tables = Tables::new(connection(&path, PATIENT));
    let kit = kit();
    let (mut a, start) = begin(&kit.both, "a", at(0));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &a.step())).unwrap().unwrap();
    let attempt = a.attempt("again").unwrap().clone();
    at_once(tables.record_settled(&shop(), &a.run, &attempt.key, &kit.no_worker, at(1)))
        .unwrap()
        .unwrap();
    let kinds = [graphs::KindAndVersion::of(&attempt.kind, &attempt.version)];

    let live = |own: &Tables| at_once(own.live());
    let occurrences = |own: &Tables| at_once(own.occurrences(&shop(), &a.run));
    let timers = |own: &Tables| at_once(own.timers(at(3600)));
    let ready =
        |own: &Tables| at_once(own.ready_attempts(&shop(), &kinds, at(0), MaxJobs::MOST, &[]));
    let kept = |own: &Tables| at_once(own.attempt(&shop(), &attempt.key));
    let limits = |own: &Tables| at_once(own.limits(at(3600)));

    let unstopped = (
        live(&tables),
        occurrences(&tables),
        timers(&tables),
        ready(&tables),
        kept(&tables),
        limits(&tables),
    );
    let stopped = (
        stopped_at_each_instruction(&path, live, &Some(Err(NotRead::Unavailable))),
        stopped_at_each_instruction(&path, occurrences, &Some(Err(NotRead::Unavailable))),
        stopped_at_each_instruction(&path, timers, &Some(Err(NotRead::Unavailable))),
        stopped_at_each_instruction(&path, ready, &Some(Err(NotRead::Unavailable))),
        stopped_at_each_instruction(&path, kept, &Some(Err(NotRead::Unavailable))),
        stopped_at_each_instruction(&path, limits, &Some(Err(NotRead::Unavailable))),
    );
    assert_eq!(stopped, unstopped);
    let Some(Ok(given)) = &unstopped.3 else {
        panic!("the ready attempts are not read");
    };
    assert_eq!(given.attempts.len(), 1);
}
