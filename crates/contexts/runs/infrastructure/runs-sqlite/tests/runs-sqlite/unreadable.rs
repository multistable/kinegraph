// SPDX-License-Identifier: Apache-2.0
//! What the database holds and the adapter cannot read back as it was kept is answered as unreadable by each call that reads it, of the port that keeps the runs and of the port that reads back the starts, and never panics the adapter: a row that this adapter could not have written, as another tool may write one, a table or a column that is gone, a damaged page, and a file that is no database.

use std::fs;
use std::path::{Path, PathBuf};

use at_once::at_once;
use kept_runs::{KeptRuns, NotKept, NotRead};
use kept_starts::KeptStarts;
use kinegraph_runs_sqlite::Tables;
use runs::RunId;

use crate::damaging::damaged_past_its_schema;
use crate::files::{connection, database};
use crate::made::{key, orders, part, shop, start, write};
use crate::shared::PATIENT;

/// What one call answered, written so that the answers of every call compare as one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    /// It answered: with a value, with the run that a key names, or that no run is kept or that it ended.
    Answered,
    /// It answered that it is unavailable.
    Unavailable,
    /// It answered that what it keeps cannot be read.
    Unreadable,
}

/// Returns how `answer` reads: [`Answer::Answered`], [`Answer::Unavailable`] or [`Answer::Unreadable`].
pub(crate) fn answered<T, E: Into<Answer>>(answer: Option<Result<T, E>>) -> Answer {
    match answer.unwrap() {
        Ok(_) => Answer::Answered,
        Err(error) => error.into(),
    }
}

impl From<NotRead> for Answer {
    fn from(not_read: NotRead) -> Self {
        match not_read {
            NotRead::Unavailable => Self::Unavailable,
            NotRead::Unreadable => Self::Unreadable,
        }
    }
}

impl From<kept_live_runs::NotStepped> for Answer {
    fn from(refusal: kept_live_runs::NotStepped) -> Self {
        match refusal {
            kept_live_runs::NotStepped::Unavailable => Self::Unavailable,
            kept_live_runs::NotStepped::Unreadable => Self::Unreadable,
            kept_live_runs::NotStepped::Ended
            | kept_live_runs::NotStepped::NotNext
            | kept_live_runs::NotStepped::OtherRecord => Self::Answered,
        }
    }
}

impl From<kept_live_runs::NotHandedOut> for Answer {
    fn from(refusal: kept_live_runs::NotHandedOut) -> Self {
        match refusal {
            kept_live_runs::NotHandedOut::Unavailable => Self::Unavailable,
            kept_live_runs::NotHandedOut::Unreadable => Self::Unreadable,
            kept_live_runs::NotHandedOut::Ended
            | kept_live_runs::NotHandedOut::NotWaiting
            | kept_live_runs::NotHandedOut::OtherRecord => Self::Answered,
        }
    }
}

impl From<kept_live_runs::NotSettled> for Answer {
    fn from(refusal: kept_live_runs::NotSettled) -> Self {
        match refusal {
            kept_live_runs::NotSettled::Unavailable => Self::Unavailable,
            kept_live_runs::NotSettled::Unreadable => Self::Unreadable,
            kept_live_runs::NotSettled::Unknown | kept_live_runs::NotSettled::Ended => {
                Self::Answered
            }
        }
    }
}

impl From<kept_live_runs::NotBeaten> for Answer {
    fn from(refusal: kept_live_runs::NotBeaten) -> Self {
        match refusal {
            kept_live_runs::NotBeaten::Unavailable => Self::Unavailable,
            kept_live_runs::NotBeaten::Unreadable => Self::Unreadable,
            kept_live_runs::NotBeaten::Unknown | kept_live_runs::NotBeaten::Ended => Self::Answered,
        }
    }
}

impl From<kept_live_runs::NotFired> for Answer {
    fn from(refusal: kept_live_runs::NotFired) -> Self {
        match refusal {
            kept_live_runs::NotFired::Unavailable => Self::Unavailable,
            kept_live_runs::NotFired::Unreadable => Self::Unreadable,
            kept_live_runs::NotFired::Ended | kept_live_runs::NotFired::NotSet => Self::Answered,
        }
    }
}

impl From<NotKept> for Answer {
    fn from(not_kept: NotKept) -> Self {
        match not_kept {
            NotKept::Unavailable => Self::Unavailable,
            NotKept::Unreadable => Self::Unreadable,
            NotKept::NoRun | NotKept::Ended => Self::Answered,
        }
    }
}

/// Returns the run `a`.
fn a() -> RunId {
    RunId("a".to_owned())
}

/// Returns what `tables` answers, on a database in which the run `a` was started in `shop` with the key `order-42`: the run that the key names, the record of `a`, what the start of `a` was kept with, the starts of pending runs, a start of `b` with the same key, and a write of `a` numbered 2 with a firing.
fn answers(tables: &Tables) -> [Answer; 6] {
    [
        answered(at_once(tables.named(&shop(), &orders(), &key("order-42")))),
        answered(at_once(tables.parts(&shop(), &a(), None))),
        answered(at_once(tables.written(&shop(), &a()))),
        answered(at_once(tables.pending())),
        answered(at_once(
            tables.start(&shop(), &start("b", Some("order-42"))),
        )),
        answered(at_once(tables.write(
            &shop(),
            &a(),
            &write(2, vec![part("firings", "pay []", "pay []", 2)]),
        ))),
    ]
}

/// Returns the adapter over a database of the test `name`'s own in which the run `a` was started in `shop` with the key `order-42`, and the path of the database.
fn with_a(name: &str) -> (Tables, PathBuf) {
    let path = database(name);
    let tables = Tables::new(connection(&path, PATIENT));
    at_once(tables.start(&shop(), &start("a", Some("order-42"))))
        .unwrap()
        .unwrap();
    (tables, path)
}

/// Returns what the adapter answers after another tool ran `written` on a database of the test `name`'s own in which the run `a` was started.
fn answers_after(name: &str, written: &str) -> [Answer; 6] {
    let (tables, path) = with_a(name);
    connection(&path, PATIENT).execute_batch(written).unwrap();
    answers(&tables)
}

/// A row of a record, a key or a part that no start or write makes is answered as unreadable by each call that reads it, and by no other call.
///
/// Scenario: on nine databases in which the run `a` was each started with a key, another tool writes, past the tables' checks and keys where it must: a key's run that is not UTF-8; a part's text, kind and place that are not UTF-8; a record's number of 0; a part's `changed` of 0; an ended mark of 2; a table of parts made again with no types, holding a text that is a BLOB; and a table of parts made again without its column of texts. Then the adapter is asked the run that the key names, the record of `a`, what the start of `a` was kept with, the starts of pending runs, a start with the same key, and a write of `a`.
///
/// Expected behavior:
/// - the key's run: the run that the key names, and the start, which reads it to answer with it, are unreadable;
/// - each text of a part, its `changed`, and the BLOB: the record is unreadable;
/// - the record's number: the record, the starts of pending runs, and the write are unreadable;
/// - the ended mark: what the start was kept with, and the write, are unreadable;
/// - the column that is gone: the record and the write are unreadable;
/// - every other call answers, and none panics.
#[test]
fn a_row_that_the_adapter_cannot_read_is_answered_as_unreadable() {
    use Answer::{Answered as Read, Unreadable as Not};
    let cases = [
        (
            "run",
            "PRAGMA foreign_keys = OFF; UPDATE runs_keys SET run = CAST(x'ff' AS TEXT);",
            [Not, Read, Read, Read, Not, Read],
        ),
        (
            "text",
            "UPDATE runs_parts SET text = CAST(x'ff' AS TEXT);",
            [Read, Not, Read, Read, Read, Read],
        ),
        (
            "kind",
            "UPDATE runs_parts SET kind = CAST(x'ff' AS TEXT);",
            [Read, Not, Read, Read, Read, Read],
        ),
        (
            "place",
            "UPDATE runs_parts SET place = CAST(x'ff' AS TEXT);",
            [Read, Not, Read, Read, Read, Read],
        ),
        (
            "number",
            "PRAGMA ignore_check_constraints = ON; UPDATE runs_records SET number = 0;",
            [Read, Not, Read, Not, Read, Not],
        ),
        (
            "changed",
            "PRAGMA ignore_check_constraints = ON; UPDATE runs_parts SET changed = 0;",
            [Read, Not, Read, Read, Read, Read],
        ),
        (
            "ended",
            "PRAGMA ignore_check_constraints = ON; UPDATE runs_records SET ended = 2;",
            [Read, Read, Not, Read, Read, Not],
        ),
        (
            "blob",
            "DROP TABLE runs_parts;
             CREATE TABLE runs_parts (space, run, kind, name, place, changed, text, PRIMARY KEY (space, run, kind, name));
             INSERT INTO runs_parts VALUES ('shop', 'a', 'run', '', '', 1, x'ff00');",
            [Read, Not, Read, Read, Read, Read],
        ),
        (
            "column",
            "DROP TABLE runs_parts;
             CREATE TABLE runs_parts (space TEXT NOT NULL, run TEXT NOT NULL, kind TEXT NOT NULL, name TEXT NOT NULL, place TEXT NOT NULL, changed INTEGER NOT NULL, PRIMARY KEY (space, run, kind, name)) STRICT;
             INSERT INTO runs_parts VALUES ('shop', 'a', 'run', '', '', 1);",
            [Read, Not, Read, Read, Read, Not],
        ),
    ];

    for (name, written, expected) in cases {
        assert_eq!(answers_after(name, written), expected, "{name}");
    }
}

/// A start's row that no start or write makes is answered as unreadable by each call that reads it, and by no other call.
///
/// Scenario: on seven databases in which the run `a` was each started with a key, another tool writes, past the tables' checks and keys where it must: a start's `started` that is no occurrence, and one that is a `timer_fired`; a start's instant that is no instant, and one that is not UTF-8; no `started` of the live run; no record of the live run; and a run's space, in its record and its `started`, that is not written as a space is. Then the adapter is asked the run that the key names, the record of `a`, what the start of `a` was kept with, the starts of pending runs, a start with the same key, and a write of `a`.
///
/// Expected behavior:
/// - each `started`, and the `started` that is not there: what the start was kept with is unreadable;
/// - each instant: what the start was kept with, and the starts of pending runs, are unreadable;
/// - the record that is not there, and the space: the starts of pending runs are unreadable;
/// - every other call answers, and none panics.
#[test]
fn a_start_that_the_adapter_cannot_read_is_answered_as_unreadable() {
    use Answer::{Answered as Read, Unreadable as Not};
    let cases = [
        (
            "started",
            "UPDATE runs_started SET started = '{}';",
            [Read, Read, Not, Read, Read, Read],
        ),
        (
            "occurrence",
            "UPDATE runs_started SET started = '{\"occurrence\":\"timer_fired\",\"key\":\"a/wait\"}';",
            [Read, Read, Not, Read, Read, Read],
        ),
        (
            "at",
            "UPDATE runs_started SET at = 'noon';",
            [Read, Read, Not, Not, Read, Read],
        ),
        (
            "utf8",
            "UPDATE runs_started SET at = CAST(x'ff' AS TEXT);",
            [Read, Read, Not, Not, Read, Read],
        ),
        (
            "gone",
            "DELETE FROM runs_started;",
            [Read, Read, Not, Read, Read, Read],
        ),
        (
            "record",
            "PRAGMA foreign_keys = OFF; DELETE FROM runs_records;",
            [Read, Read, Read, Not, Read, Read],
        ),
        (
            "space",
            "PRAGMA foreign_keys = OFF; UPDATE runs_records SET space = 'Shop!'; UPDATE runs_started SET space = 'Shop!';",
            [Read, Read, Read, Not, Read, Read],
        ),
    ];

    for (name, written, expected) in cases {
        assert_eq!(answers_after(name, written), expected, "{name}");
    }
}

/// A call over a column that is gone answers that what is kept cannot be read the first time and each time after, from an adapter that was open before the column went.
///
/// Scenario: an adapter keeps the run `a`; another tool makes the table of parts again without its column of texts, and writes the run's part in it again; the adapter, open throughout, is asked the record of `a` twice in a row.
///
/// Expected behavior:
/// - each answer is that what is kept cannot be read.
#[test]
fn a_column_that_is_gone_is_unreadable_each_time_it_is_asked() {
    let (tables, path) = with_a("column-gone");
    connection(&path, PATIENT)
        .execute_batch(
            "DROP TABLE runs_parts;
             CREATE TABLE runs_parts (space TEXT NOT NULL, run TEXT NOT NULL, kind TEXT NOT NULL, name TEXT NOT NULL, place TEXT NOT NULL, changed INTEGER NOT NULL, PRIMARY KEY (space, run, kind, name)) STRICT;
             INSERT INTO runs_parts VALUES ('shop', 'a', 'run', '', '', 1);",
        )
        .unwrap();

    let first = at_once(tables.parts(&shop(), &a(), None));
    let second = at_once(tables.parts(&shop(), &a(), None));

    assert_eq!(
        (first, second),
        (
            Some(Err(NotRead::Unreadable)),
            Some(Err(NotRead::Unreadable))
        )
    );
}

/// Each call over a table that another tool dropped answers that what is kept cannot be read.
///
/// Scenario: on a new database, another connection drops runs' four tables, and the adapter is asked each of its calls.
///
/// Expected behavior:
/// - each answers that what is kept cannot be read.
#[test]
fn each_call_over_a_table_that_is_gone_is_unreadable() {
    let path = database("dropped");
    let tables = Tables::new(connection(&path, PATIENT));
    connection(&path, PATIENT)
        .execute_batch(
            "DROP TABLE runs_parts; DROP TABLE runs_started;
             DROP TABLE runs_keys; DROP TABLE runs_records;",
        )
        .unwrap();

    assert_eq!(answers(&tables), [Answer::Unreadable; 6]);
}

/// Each call over a database whose pages past its schema's are damaged answers that what is kept cannot be read.
///
/// Scenario: a database keeps the run `a`, and every connection to it is closed, so that no write-ahead log is left; every page but those that hold its schema is overwritten with `0xff`; then an adapter is opened on it and asked each of its calls.
///
/// Expected behavior:
/// - each answers that what is kept cannot be read.
#[test]
fn each_call_over_a_damaged_page_is_unreadable() {
    let path = {
        let (tables, path) = with_a("damaged");
        drop(tables);
        path
    };
    damaged_past_its_schema(&path);
    let tables = Tables::new(connection(&path, PATIENT));

    assert_eq!(answers(&tables), [Answer::Unreadable; 6]);
}

/// Each call over a file that is no database answers that what is kept cannot be read.
///
/// Scenario: an adapter keeps the run `a`; another connection moves the write-ahead log into the file and empties it, so that the adapter reads the file itself; the file's first 100 bytes, its header, are overwritten with 0; then the adapter, open throughout, is asked each of its calls.
///
/// Expected behavior:
/// - each answers that what is kept cannot be read.
#[test]
fn each_call_over_a_file_that_is_no_database_is_unreadable() {
    let (tables, path) = with_a("no-database");
    made_no_database(&path);

    assert_eq!(answers(&tables), [Answer::Unreadable; 6]);
}

/// Makes the database at `path` a file that is no database, while an adapter holds it open: another connection moves the write-ahead log into the file and empties it, so that the adapter reads the file itself, and the file's first 100 bytes, its header, are overwritten with 0.
pub(crate) fn made_no_database(path: &Path) {
    connection(path, PATIENT)
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
        .unwrap();
    let mut file = fs::read(path).unwrap();
    for byte in file.iter_mut().take(100) {
        *byte = 0;
    }
    fs::write(path, file).unwrap();
}
