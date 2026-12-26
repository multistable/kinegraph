// SPDX-License-Identifier: Apache-2.0
//! A call answers that it is unavailable where it is not served for any cause but what the database holds, and a start or a write then keeps nothing: each call, a start's reading back and the list of the starts of pending runs among them, where SQLite interrupts it, and those two where SQLite stops them at any of their instructions; a start and a write, where another connection holds the write lock past the busy time, or where SQLite refuses one of its statements after others. A start and a write answer so too where the adapter refuses them itself: a number past 2⁶³ − 1, which SQLite's whole numbers do not reach, and a start whose run's id is kept already in its space.

use std::num::NonZeroU64;

use at_once::at_once;
use kept_runs::{Keep, KeptParts, KeptRuns, NotKept, NotRead};
use kept_starts::KeptStarts;
use kinegraph_runs_sqlite::Tables;
use runs::RunId;

use crate::files::{connection, database};
use crate::made::{key, numbered, orders, part, shop, start, write};
use crate::shared::{HASTY, PATIENT};
use crate::whole::stopped_at_each_instruction;

/// Returns the run `a`.
fn a() -> RunId {
    RunId("a".to_owned())
}

/// Returns the record of the run `a` as its start alone keeps it.
fn as_started() -> KeptParts {
    KeptParts {
        number: numbered(1),
        parts: vec![part("run", "", "", 1)],
    }
}

/// Each call that SQLite interrupts answers that it is unavailable.
///
/// Scenario: on a database in which the run `a` was started with the key `order-42`, an adapter is given a connection whose progress handler asks SQLite to interrupt each statement at its first instruction; it is asked the run that the key names, the record of `a`, to keep a start of `b`, to write `a`, what the start of `a` was kept with, and the starts of pending runs.
///
/// Expected behavior:
/// - each of the four reads answers that it is unavailable, and the start and the write so too.
#[test]
fn each_call_that_sqlite_interrupts_is_unavailable() {
    let path = database("interrupted");
    at_once(Tables::new(connection(&path, PATIENT)).start(&shop(), &start("a", Some("order-42"))))
        .unwrap()
        .unwrap();
    let mut own = connection(&path, PATIENT);
    own.progress_handler(1, Some(|| true)).unwrap();
    let tables = Tables::new(own);

    assert_eq!(
        (
            at_once(tables.named(&shop(), &orders(), &key("order-42"))),
            at_once(tables.parts(&shop(), &a(), None)),
            at_once(tables.start(&shop(), &start("b", None))),
            at_once(tables.write(&shop(), &a(), &write(2, vec![]))),
            at_once(tables.written(&shop(), &a())),
            at_once(tables.pending()),
        ),
        (
            Some(Err(NotRead::Unavailable)),
            Some(Err(NotRead::Unavailable)),
            Some(Err(NotKept::Unavailable)),
            Some(Err(NotKept::Unavailable)),
            Some(Err(NotRead::Unavailable)),
            Some(Err(NotRead::Unavailable)),
        )
    );
}

/// Each reading back of the starts, stopped by SQLite at any of the instructions that SQLite runs for it, answers that it is unavailable, and once it is not stopped gives what it gives unstopped.
///
/// Scenario: on a database in a file, the runs `a`, `b` and `c` are started. What the start of `a` was kept with, and the starts of pending runs, are each asked unstopped; then each is asked again through an adapter whose connection SQLite stops at the first instruction that it runs for the call, then at the second, and so on, until it is not answered as unavailable.
///
/// Expected behavior:
/// - unstopped, the start of `a` is read back, and the list of the starts of pending runs holds the three;
/// - each call that SQLite stopped, at its transaction, at a statement's preparation, at a row or at its commit, answers that it is unavailable;
/// - each then gives what it gave unstopped.
#[test]
fn each_reading_back_of_the_starts_stopped_at_any_of_its_instructions_is_unavailable() {
    let path = database("stopped-starts");
    let tables = Tables::new(connection(&path, PATIENT));
    for run in ["a", "b", "c"] {
        at_once(tables.start(&shop(), &start(run, None)))
            .unwrap()
            .unwrap();
    }
    let written = |own: &Tables| at_once(own.written(&shop(), &a()));
    let pending = |own: &Tables| at_once(own.pending());

    let unstopped = (written(&tables), pending(&tables));
    let stopped = (
        stopped_at_each_instruction(&path, written, &Some(Err(NotRead::Unavailable))),
        stopped_at_each_instruction(&path, pending, &Some(Err(NotRead::Unavailable))),
    );
    assert_eq!(stopped, unstopped);
    let (start_of_a, listed) = unstopped;
    assert_eq!(
        (
            matches!(start_of_a, Some(Ok(Some(_)))),
            listed.map(|listed| listed.map(|listed| listed.len()))
        ),
        (true, Some(Ok(3)))
    );
}

/// A start and a write that wait past their busy time for the write lock are unavailable, keep nothing, and the reads answer meanwhile.
///
/// Scenario: the run `a` is kept; an adapter's connection, with a short busy time, is opened to the database; a second connection begins a transaction that takes the write lock, and holds it; the adapter is asked to keep a start of `b` with a key, to write `a`, and the record of `a`; then the second connection rolls back, and the adapter is asked the record of `a`, the record of `b`, and the run that `b`'s key names.
///
/// Expected behavior:
/// - the start and the write answer that they are unavailable;
/// - the record of `a` is answered while the lock is held, as its start kept it, since a writer does not stop a reader in the write-ahead log;
/// - once the lock is let go, nothing of either was kept: `a` is as its start kept it, `b` is not kept, and its key names no run.
#[test]
fn a_start_and_a_write_that_wait_past_their_busy_time_are_unavailable_and_keep_nothing() {
    let path = database("held");
    at_once(Tables::new(connection(&path, PATIENT)).start(&shop(), &start("a", None)))
        .unwrap()
        .unwrap();
    let tables = Tables::new(connection(&path, HASTY));
    let holder = connection(&path, PATIENT);
    holder.execute_batch("BEGIN IMMEDIATE").unwrap();
    let later = write(2, vec![part("run", "", "", 2)]);

    assert_eq!(
        (
            at_once(tables.start(&shop(), &start("b", Some("order-43")))),
            at_once(tables.write(&shop(), &a(), &later)),
            at_once(tables.parts(&shop(), &a(), None)),
        ),
        (
            Some(Err(NotKept::Unavailable)),
            Some(Err(NotKept::Unavailable)),
            Some(Ok(Some(as_started()))),
        )
    );
    holder.execute_batch("ROLLBACK").unwrap();
    assert_eq!(
        (
            at_once(tables.parts(&shop(), &a(), None)),
            at_once(tables.parts(&shop(), &RunId("b".to_owned()), None)),
            at_once(tables.named(&shop(), &orders(), &key("order-43"))),
        ),
        (Some(Ok(Some(as_started()))), Some(Ok(None)), Some(Ok(None)))
    );
}

/// A number past 2⁶³ − 1 is unavailable and keeps nothing, and an `after` past it holds no part.
///
/// Scenario: the run `a` is kept; the adapter is asked to keep a start of `b` whose first write is numbered 2⁶⁴ − 1, and one of `c` whose part is changed at 2⁶⁴ − 1; to write `a` numbered 2⁶⁴ − 1, and numbered 2 with a part changed at 2⁶⁴ − 1; and the record of `a` after 2⁶⁴ − 1, and whole.
///
/// Expected behavior:
/// - each start and each write answers that it is unavailable;
/// - the record of `a` after 2⁶⁴ − 1 holds its number and no part, and whole it is as its start kept it; `b` and `c` are not kept.
#[test]
fn a_number_past_what_sqlite_keeps_is_unavailable_and_keeps_nothing() {
    let path = database("past");
    let tables = Tables::new(connection(&path, PATIENT));
    at_once(tables.start(&shop(), &start("a", None)))
        .unwrap()
        .unwrap();
    let past = part("tokens", "t", "0", u64::MAX);
    let mut numbered_past = start("b", None);
    numbered_past.record.number = NonZeroU64::MAX;
    let mut changed_past = start("c", None);
    changed_past.record.parts.push(past.clone());
    let mut written_past = write(2, vec![]);
    written_past.number = NonZeroU64::MAX;

    assert_eq!(
        (
            at_once(tables.start(&shop(), &numbered_past)),
            at_once(tables.start(&shop(), &changed_past)),
            at_once(tables.write(&shop(), &a(), &written_past)),
            at_once(tables.write(&shop(), &a(), &write(2, vec![past]))),
        ),
        (
            Some(Err(NotKept::Unavailable)),
            Some(Err(NotKept::Unavailable)),
            Some(Err(NotKept::Unavailable)),
            Some(Err(NotKept::Unavailable)),
        )
    );
    assert_eq!(
        (
            at_once(tables.parts(&shop(), &a(), Some(NonZeroU64::MAX))),
            at_once(tables.parts(&shop(), &a(), None)),
            at_once(tables.parts(&shop(), &RunId("b".to_owned()), None)),
            at_once(tables.parts(&shop(), &RunId("c".to_owned()), None)),
        ),
        (
            Some(Ok(Some(KeptParts {
                number: numbered(1),
                parts: Vec::new()
            }))),
            Some(Ok(Some(as_started()))),
            Some(Ok(None)),
            Some(Ok(None)),
        )
    );
}

/// A start whose run's id is kept already in its space is unavailable and keeps nothing; one whose key names a run is answered with it all the same.
///
/// Scenario: the run `a` is kept with the key `order-42`; the adapter is asked to keep a start of `a` again, with the key `order-43`, and a start of `a` again with the key `order-42`; then the run that `order-43` names, and the record of `a`.
///
/// Expected behavior:
/// - the first answers that it is unavailable, and `order-43` names no run;
/// - the second is answered with `a`, as a start whose key names a run is;
/// - the record of `a` is as its start kept it.
#[test]
fn a_start_whose_run_is_kept_already_is_unavailable_and_keeps_nothing() {
    let path = database("kept-already");
    let tables = Tables::new(connection(&path, PATIENT));
    at_once(tables.start(&shop(), &start("a", Some("order-42"))))
        .unwrap()
        .unwrap();

    assert_eq!(
        (
            at_once(tables.start(&shop(), &start("a", Some("order-43")))),
            at_once(tables.named(&shop(), &orders(), &key("order-43"))),
            at_once(tables.start(&shop(), &start("a", Some("order-42")))),
            at_once(tables.parts(&shop(), &a(), None)),
        ),
        (
            Some(Err(NotKept::Unavailable)),
            Some(Ok(None)),
            Some(Ok(Keep::Named(a()))),
            Some(Ok(Some(as_started()))),
        )
    );
}

/// A write that SQLite refuses part of the way through keeps nothing of it.
///
/// Scenario: the run `a` is kept; another connection makes a trigger that refuses every change of a record's number; the adapter is asked to write `a`, numbered 2, with a firing, which keeps the firing before it changes the number; then the record of `a`.
///
/// Expected behavior:
/// - the write answers that it is unavailable;
/// - the record of `a` is as its start kept it: the firing kept before the refusal was not kept.
#[test]
fn a_write_whose_number_sqlite_refuses_keeps_nothing() {
    let path = database("refused-part-way");
    let tables = Tables::new(connection(&path, PATIENT));
    at_once(tables.start(&shop(), &start("a", None)))
        .unwrap()
        .unwrap();
    connection(&path, PATIENT)
        .execute_batch(
            "CREATE TRIGGER refused BEFORE UPDATE OF number ON runs_records \
             BEGIN SELECT RAISE(ABORT, 'refused'); END;",
        )
        .unwrap();
    let firing = part("firings", "pay []", "pay []", 2);

    assert_eq!(
        (
            at_once(tables.write(&shop(), &a(), &write(2, vec![firing]))),
            at_once(tables.parts(&shop(), &a(), None)),
        ),
        (
            Some(Err(NotKept::Unavailable)),
            Some(Ok(Some(as_started())))
        )
    );
}
