// SPDX-License-Identifier: Apache-2.0
//! What the tables of live runs hold and the adapter cannot read back as it was kept is answered as unreadable by the local runner's own port, the first time and each time after: a row that this adapter could not have written, a table or a column that is gone, a damaged page, and a file that is no database.

use std::path::PathBuf;

use at_once::at_once;
use graphs::KindAndVersion;
use kept_live_runs::{HandOut, KeptLiveRuns, StepWrite};
use kept_runs::KeptRuns;
use kinegraph_runs_sqlite::Tables;
use runs::{AttemptKey, MaxJobs, Occurrence, RunId, Settled, TimerKey};

use crate::answer::Answer;
use crate::damaging::damaged_past_its_schema;
use crate::files::{connection, database};
use crate::made::shop;
use crate::shared::PATIENT;
use crate::unreadable::{answered, made_no_database};
use crate::walked::{Walking, at, begin, kit, told};

/// What the tests ask of the store: a step, a hand-out, a settlement and a timer's firing, each of a live run and each kept were the store readable, and what the reads name.
struct Asks {
    /// The run of the suite's own document, stepped once, with its attempt at `refund` handed out and settled.
    a: RunId,
    /// The run of two waits, stepped once.
    b: RunId,
    /// The step of `a` that takes the settlement.
    step: StepWrite,
    /// The hand-out of `a`'s attempt at `again`.
    hand_out: HandOut,
    /// `a`'s attempt at `again`, which waits.
    again: AttemptKey,
    /// The engine's settlement of it.
    settlement: Settled,
    /// `b`'s first timer.
    timer: TimerKey,
    /// `c`'s attempt, which a worker holds.
    held: AttemptKey,
    /// The kind of every attempt.
    kinds: [KindAndVersion; 1],
}

/// Returns an adapter over a database of the test `name`'s own, with its path, in which `a`, a run of the suite's own document, is stepped once, which opens two attempts and sets a timer, and its attempt at `refund` is handed out and settled; and `b`, a run of two waits, is stepped once, which sets its two timers; with what the tests ask.
fn kept(name: &str) -> (Tables, PathBuf, Asks) {
    let path = database(name);
    let tables = Tables::new(connection(&path, PATIENT));
    let kit = kit();
    let (mut a, start) = begin(&kit.both, "a", at(0));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &a.step())).unwrap().unwrap();
    at_once(tables.hand_out(&shop(), &a.handing(&kit.worker, at(0))))
        .unwrap()
        .unwrap();
    let key = a.attempt("refund").unwrap().key.clone();
    let settlement = kit.refunded.clone();
    at_once(tables.record_settled(&shop(), &a.run, &key, &settlement, at(1)))
        .unwrap()
        .unwrap();
    a.recorded(Occurrence::AttemptSettled { key, settlement }, at(1));
    let again = a.attempt("again").unwrap().clone();
    let hand_out = a.hand_out("again", None, at(2)).unwrap().0;
    let (mut b, start) = begin(&kit.two_waits, "b", at(0));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &b.step())).unwrap().unwrap();
    let (mut c, start) = begin(&kit.thin, "c", at(0));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &c.step())).unwrap().unwrap();
    at_once(tables.hand_out(&shop(), &c.handing(&kit.worker, at(0))))
        .unwrap()
        .unwrap();
    let asks = Asks {
        a: a.run.clone(),
        b: b.run.clone(),
        step: a.step(),
        hand_out,
        again: again.key.clone(),
        settlement: kit.no_worker.clone(),
        timer: b.timer("early"),
        held: c.attempt("refund").unwrap().key.clone(),
        kinds: [KindAndVersion::of(&again.kind, &again.version)],
    };
    (tables, path, asks)
}

/// Returns what each read of the port answers over `tables`, asked twice in a row: the live runs, `a`'s occurrences, the timers, the ready attempts, `again` and the limits.
fn reads(tables: &Tables, asks: &Asks) -> Vec<Answer> {
    let mut answers = Vec::new();
    for _ in 0..2 {
        answers.extend([
            answered(at_once(tables.live())),
            answered(at_once(tables.occurrences(&shop(), &asks.a))),
            answered(at_once(tables.timers(at(3600)))),
            answered(at_once(tables.ready_attempts(
                &shop(),
                &asks.kinds,
                at(0),
                MaxJobs::MOST,
                &[],
            ))),
            answered(at_once(tables.attempt(&shop(), &asks.again))),
            answered(at_once(tables.limits(at(3600)))),
        ]);
    }
    answers
}

/// Returns what each read of the port answers over `tables`, asked twice in a row, and then each of its writes, asked twice in a row: the step, the hand-out, the settlement, the firing, the message and the beat.
fn answers(tables: &Tables, asks: &Asks) -> Vec<Answer> {
    let mut answers = reads(tables, asks);
    for _ in 0..2 {
        answers.extend([
            answered(at_once(tables.step(&shop(), &asks.step))),
            answered(at_once(tables.hand_out(&shop(), &asks.hand_out))),
            answered(at_once(tables.record_settled(
                &shop(),
                &asks.a,
                &asks.again,
                &asks.settlement,
                at(3),
            ))),
            answered(at_once(tables.record_fired(
                &shop(),
                &asks.b,
                &asks.timer,
                at(30),
            ))),
            answered(at_once(tables.record_message(
                &shop(),
                &asks.a,
                &told("m1"),
                at(3),
            ))),
            answered(at_once(tables.beat(&shop(), &asks.held, at(1)))),
        ]);
    }
    answers
}

/// Returns each row that `each_read_that_meets_a_row_not_as_written_is_unreadable_each_time` has another connection write, with the place among the answers of `reads` of the read that meets it; `not_an_instant` is what it writes where an instant is to name none.
fn not_as_written(not_an_instant: &str) -> [(String, usize); 12] {
    [
        ("UPDATE runs_occurrences SET occurrence = '[]'", 1),
        ("UPDATE runs_occurrences SET at = 'noon'", 1),
        (
            "PRAGMA ignore_check_constraints = ON; \
             UPDATE runs_occurrences SET number = 0 WHERE run = 'a'",
            1,
        ),
        (
            "PRAGMA ignore_check_constraints = ON; \
             UPDATE runs_progress SET given = 0 WHERE run = 'a'",
            1,
        ),
        (
            "PRAGMA ignore_check_constraints = ON; \
             UPDATE runs_progress SET taken = given + 1 WHERE run = 'a'",
            1,
        ),
        (
            "UPDATE runs_attempts SET attempt = '{' WHERE key LIKE '%again%'",
            3,
        ),
        (
            "UPDATE runs_attempts SET attempt = '{' WHERE key LIKE '%again%'",
            4,
        ),
        (
            "UPDATE runs_attempts SET handed_out_at = 'noon' WHERE key LIKE '%again%'",
            4,
        ),
        (
            &format!("UPDATE runs_timers SET at = '{not_an_instant}' WHERE key LIKE '%early%'")
                as &str,
            2,
        ),
        (
            &format!(
                "UPDATE runs_attempts SET ready_at = '{not_an_instant}' WHERE key LIKE '%again%'"
            ) as &str,
            3,
        ),
        (
            &format!(
                "UPDATE runs_attempts SET first_limit_at = '{not_an_instant}' WHERE key LIKE '%again%'"
            ) as &str,
            5,
        ),
        (
            "PRAGMA ignore_check_constraints = ON; \
             UPDATE runs_attempts SET first_limit = 'Lost' WHERE key LIKE '%again%'",
            5,
        ),
    ]
    .map(|(row, read)| (row.to_owned(), read))
}

/// Each read that meets a row not as the adapter writes it answers that what is kept cannot be read, the first time and each time after.
///
/// Scenario: for each row of `not_as_written`, in a database of its own as `kept` leaves it, another connection writes it, and the adapter is asked the read that meets it twice: `a`'s settlement written as `[]`, its instant as `noon`, and, past the tables' checks, its number as 0, its progress's last given as 0, and its last taken as one past its last given, for `a`'s occurrences; `again`'s text written as `{`, for the ready attempts and for `again`; `again`'s instant of its hand-out as `noon`, for `again`; `b`'s first timer's instant as a text of 30 bytes that names no instant and comes before every other, for the timers whose instant came, and for the next one after them; `again`'s ready instant so, for the next ready instant; and `again`'s first limit's instant so, and its first limit as `Lost`, past the table's check, for the limits. Then, for each of these rows of `c`'s attempt, which a worker holds, the adapter is asked a beat of it twice: its instant of its hand-out as `noon`, its text as `{`, its first limit's instant as a text of 30 bytes that names no instant, and its first limit as `Lost`.
///
/// Expected behavior:
/// - each read, and each beat, answers that what is kept cannot be read, both times.
#[test]
fn each_read_that_meets_a_row_not_as_written_is_unreadable_each_time() {
    let not_an_instant = "2026-12-24T12:00:0X.000000000Z";
    let rows = not_as_written(not_an_instant);
    let timer_next =
        format!("UPDATE runs_timers SET at = '{not_an_instant}' WHERE key LIKE '%early%'");

    for (row, read) in rows {
        let (tables, path, asks) = kept("row-not-as-written");
        connection(&path, PATIENT).execute_batch(&row).unwrap();
        let answers = reads(&tables, &asks);
        assert_eq!(
            (answers[read], answers[read + 6]),
            (Answer::Unreadable, Answer::Unreadable),
            "{row}"
        );
    }
    let (tables, path, _) = kept("next-not-as-written");
    connection(&path, PATIENT)
        .execute_batch(&timer_next)
        .unwrap();
    let next = || answered(at_once(tables.timers(at(0))));
    assert_eq!([next(), next()], [Answer::Unreadable; 2]);

    for row in [
        "UPDATE runs_attempts SET handed_out_at = 'noon' WHERE run = 'c'".to_owned(),
        "UPDATE runs_attempts SET attempt = '{' WHERE run = 'c'".to_owned(),
        format!("UPDATE runs_attempts SET first_limit_at = '{not_an_instant}' WHERE run = 'c'"),
        "PRAGMA ignore_check_constraints = ON; \
         UPDATE runs_attempts SET first_limit = 'Lost' WHERE run = 'c'"
            .to_owned(),
    ] {
        let (tables, path, asks) = kept("beat-not-as-written");
        connection(&path, PATIENT).execute_batch(&row).unwrap();
        let beat = || answered(at_once(tables.beat(&shop(), &asks.held, at(1))));
        assert_eq!([beat(), beat()], [Answer::Unreadable; 2], "{row}");
    }
}

/// Each call of the port over the tables of live runs, gone, answers that what is kept cannot be read, the first time and each time after, from an adapter that was open before they went.
///
/// Scenario: in a database as `kept` leaves it, another connection drops the tables of the occurrences, the progress, the attempts and the timers; the adapter, open throughout, is asked each read twice, and then each write twice.
///
/// Expected behavior:
/// - each answers that what is kept cannot be read, both times.
#[test]
fn each_call_over_the_tables_of_live_runs_gone_is_unreadable_each_time() {
    let (tables, path, asks) = kept("live-tables-gone");
    connection(&path, PATIENT)
        .execute_batch(
            "DROP TABLE runs_occurrences; DROP TABLE runs_progress;
             DROP TABLE runs_attempts; DROP TABLE runs_timers;",
        )
        .unwrap();

    let answers = answers(&tables, &asks);
    assert_eq!(answers, vec![Answer::Unreadable; 24]);
}

/// A read over a column of the attempts that is gone answers that what is kept cannot be read, the first time and each time after.
///
/// Scenario: in a database as `kept` leaves it, another connection makes the table of attempts again without its columns of first limits and of texts, with its rows; the adapter, open throughout, is asked the ready attempts, `again` and the limits twice.
///
/// Expected behavior:
/// - each answers that what is kept cannot be read, both times.
#[test]
fn a_read_over_a_column_that_is_gone_is_unreadable_each_time() {
    let (tables, path, asks) = kept("live-column-gone");
    connection(&path, PATIENT)
        .execute_batch(
            "CREATE TEMP TABLE kept AS SELECT space, key, run, kind, version, ready_at, handed_out_at, ended FROM runs_attempts;
             DROP TABLE runs_attempts;
             CREATE TABLE runs_attempts (space TEXT NOT NULL, key TEXT NOT NULL, run TEXT NOT NULL, kind TEXT NOT NULL, version TEXT NOT NULL, ready_at TEXT NOT NULL, handed_out_at TEXT, ended INTEGER NOT NULL, PRIMARY KEY (space, key)) STRICT;
             INSERT INTO runs_attempts SELECT * FROM kept;",
        )
        .unwrap();

    let answers = reads(&tables, &asks);
    assert_eq!(
        [
            answers[3],
            answers[4],
            answers[5],
            answers[9],
            answers[10],
            answers[11]
        ],
        [Answer::Unreadable; 6]
    );
}

/// Each call of the port over a database whose pages past its schema's are damaged answers that what is kept cannot be read, the first time and each time after.
///
/// Scenario: a database is left as `kept` leaves it, and every connection to it is closed, so that no write-ahead log is left; every page but those that hold its schema, more than its first, is overwritten with `0xff`; then an adapter is opened on it and asked each read twice, and then each write twice.
///
/// Expected behavior:
/// - each answers that what is kept cannot be read, both times.
#[test]
fn each_call_over_a_damaged_page_is_unreadable_each_time() {
    let (tables, path, asks) = kept("live-damaged");
    drop(tables);
    damaged_past_its_schema(&path);
    let tables = Tables::new(connection(&path, PATIENT));

    let answers = answers(&tables, &asks);
    assert_eq!(answers, vec![Answer::Unreadable; 24]);
}

/// Each call of the port over a file that is no database answers that what is kept cannot be read, the first time and each time after.
///
/// Scenario: in a database as `kept` leaves it, the file is made one that is no database, as `made_no_database` says; then the adapter, open throughout, is asked each read twice, and then each write twice.
///
/// Expected behavior:
/// - each answers that what is kept cannot be read, both times.
#[test]
fn each_call_over_a_file_that_is_no_database_is_unreadable_each_time() {
    let (tables, path, asks) = kept("live-no-database");
    made_no_database(&path);

    let answers = answers(&tables, &asks);
    assert_eq!(answers, vec![Answer::Unreadable; 24]);
}
