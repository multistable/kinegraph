// SPDX-License-Identifier: Apache-2.0
//! The tests of the five functions over a caller's transaction, which stand beside them since they are the crate's own, each as the head of `src/store.rs` lists it: the record's write, the run's end, and the reads of the run's first occurrence, of its digest and ended mark, and of the runs that have not ended.

#[path = "../../tests/runs-sqlite/made.rs"]
mod made;

use std::num::NonZeroU64;

use access::Space;
use graphs::Digest;
use kept_runs::{Keep, KeptParts, NotRead};
use runs::{Occurrence, RunId};
use sqlite::{Connection, forward, memory, read, write};

use super::{
    Written, first_occurrence, live_runs, named, parts, record_written, run_ended, run_of, start,
};
use crate::MAKE_TABLES;
use made::{key, numbered, part, revision, shop, start as started};

/// Returns a database in memory with runs' tables, in which the run `a` was started with the key `order-42`.
fn with_a() -> Connection {
    let mut connection = memory().unwrap();
    forward(&mut connection, &[MAKE_TABLES]).unwrap();
    assert_eq!(
        start(&mut connection, &shop(), &started("a", Some("order-42"))),
        Ok(Keep::Kept)
    );
    connection
}

/// Returns the run `a`.
fn a() -> RunId {
    RunId("a".to_owned())
}

/// The record's write is made only from the number that the store holds, and keeps each part by the ordered rule.
///
/// Scenario: on the run `a`, kept at number 1, in one transaction: a write from 2 to 3; a write from 1 to 2 of a firing changed at 2; and a write from 2 to 2 of the run's own fields changed at 1, with another text. Then the record is read.
///
/// Expected behavior:
/// - the write from 2 is answered that the store holds another number, and writes nothing;
/// - the write from 1 is made, and the one from 2 is made and keeps no part, since its part is not greater than the one held;
/// - the record is numbered 2, with the start's own fields and the firing.
#[test]
fn the_record_is_written_only_from_the_number_that_the_store_holds() {
    let mut connection = with_a();
    let (space, run) = (shop(), a());
    let firing = part("firings", "pay []", "pay []", 2);
    let mut later = part("run", "", "", 1);
    later.text = "{}".to_owned();

    let writing = write(&mut connection).unwrap();
    let answers = [
        record_written(&writing, &space, &run, numbered(2), numbered(3), &[]),
        record_written(
            &writing,
            &space,
            &run,
            numbered(1),
            numbered(2),
            std::slice::from_ref(&firing),
        ),
        record_written(&writing, &space, &run, numbered(2), numbered(2), &[later]),
    ];
    writing.commit().unwrap();

    assert_eq!(
        answers,
        [
            Ok(Written::OtherRecord),
            Ok(Written::Made),
            Ok(Written::Made)
        ]
    );
    assert_eq!(
        parts(&mut connection, &space, &run, None),
        Ok(Some(KeptParts {
            number: numbered(2),
            parts: vec![firing, part("run", "", "", 1)],
        }))
    );
}

/// The record's write of a run that has ended writes nothing, whatever number the store holds.
///
/// Scenario: on the run `a`, kept at number 1, in one transaction: the run's end, then a write from 1 to 2 of a firing changed at 2, and a write from 2 to 3. Then the record is read.
///
/// Expected behavior:
/// - each write is answered that the run has ended;
/// - the record is numbered 1, with the start's own fields alone.
#[test]
fn the_record_s_write_of_a_run_that_has_ended_writes_nothing() {
    let mut connection = with_a();
    let (space, run) = (shop(), a());
    let firing = part("firings", "pay []", "pay []", 2);

    let writing = write(&mut connection).unwrap();
    let ended = run_ended(&writing, &space, &run);
    let answers = [
        record_written(&writing, &space, &run, numbered(1), numbered(2), &[firing]),
        record_written(&writing, &space, &run, numbered(2), numbered(3), &[]),
    ];
    writing.commit().unwrap();

    assert_eq!(ended, Ok(()));
    assert_eq!(answers, [Ok(Written::Ended), Ok(Written::Ended)]);
    assert_eq!(
        parts(&mut connection, &space, &run, None),
        Ok(Some(KeptParts {
            number: numbered(1),
            parts: vec![part("run", "", "", 1)],
        }))
    );
}

/// The record's write makes the number the greater of the one held and its own.
///
/// Scenario: on the run `a`, kept at number 1, in one transaction: a write from 1 to 4, and a write from 4 to 2. Then the record is read.
///
/// Expected behavior:
/// - each is made;
/// - the record is numbered 4, as the first write left it.
#[test]
fn the_record_s_write_keeps_the_greater_number() {
    let mut connection = with_a();
    let (space, run) = (shop(), a());

    let writing = write(&mut connection).unwrap();
    let answers = [
        record_written(&writing, &space, &run, numbered(1), numbered(4), &[]),
        record_written(&writing, &space, &run, numbered(4), numbered(2), &[]),
    ];
    writing.commit().unwrap();

    assert_eq!(answers, [Ok(Written::Made), Ok(Written::Made)]);
    assert_eq!(
        parts(&mut connection, &space, &run, None).map(|record| record.map(|kept| kept.number)),
        Ok(Some(numbered(4)))
    );
}

/// A `started` whose input nests as deep as a value may is read back as it was kept.
///
/// Scenario: a run `deep` is started with an input of 128 lists, each in the next, around the number 1, which bounds §1 lets in, so that its `started` nests one level more; then its first occurrence is read.
///
/// Expected behavior:
/// - the first occurrence is the start's `started`, equal to the one kept, with the instant of its start.
#[test]
fn a_started_that_nests_as_deep_as_a_value_may_is_read_back_as_it_was_kept() {
    let mut connection = with_a();
    let space = shop();
    let mut deep = started("deep", None);
    deep.started.input = (0..128).fold(serde_json::json!(1), |inner, _| serde_json::json!([inner]));

    let kept = start(&mut connection, &space, &deep);
    let reading = read(&mut connection).unwrap();

    assert_eq!(kept, Ok(Keep::Kept));
    assert_eq!(
        first_occurrence(&reading, &space, &RunId("deep".to_owned())),
        Ok(Some((Occurrence::Started(deep.started), deep.at)))
    );
}

/// The record's write and the run's end of a run that is not kept are unreadable, since a live run has a record.
///
/// Scenario: on a database in which only the run `a` is kept, the record's write and the run's end are each asked of the run `b`.
///
/// Expected behavior:
/// - each is answered as unreadable.
#[test]
fn the_record_s_write_and_the_end_of_no_run_kept_are_unreadable() {
    let mut connection = with_a();
    let (space, run) = (shop(), RunId("b".to_owned()));

    let writing = write(&mut connection).unwrap();

    assert_eq!(
        (
            record_written(&writing, &space, &run, numbered(1), numbered(2), &[]),
            run_ended(&writing, &space, &run),
        ),
        (Err(NotRead::Unreadable), Err(NotRead::Unreadable))
    );
}

/// A number past the greatest that SQLite keeps is unavailable, in the record's write as in a part.
///
/// Scenario: on the run `a`, kept at number 1, the record's write is asked from 1 to 2⁶⁴ − 1, and from 1 to 2 with a part changed at 2⁶⁴ − 1.
///
/// Expected behavior:
/// - each is answered as unavailable.
#[test]
fn a_number_past_what_sqlite_keeps_is_unavailable_in_the_record_s_write() {
    let mut connection = with_a();
    let (space, run) = (shop(), a());
    let past = part("tokens", "t", "0", u64::MAX);

    let writing = write(&mut connection).unwrap();

    assert_eq!(
        [
            record_written(&writing, &space, &run, numbered(1), NonZeroU64::MAX, &[]),
            record_written(&writing, &space, &run, numbered(1), numbered(2), &[past]),
        ],
        [Err(NotRead::Unavailable), Err(NotRead::Unavailable)]
    );
}

/// A run's first occurrence and its digest are read while it is live; its end marks it and takes its first occurrence away, and its digest and its key stay.
///
/// Scenario: the run `a`, started with a key, is read for its first occurrence and for its digest and ended mark; the run's end is made and committed; and both are read again, with the run that the key names.
///
/// Expected behavior:
/// - before the end, the first occurrence is the start's `started` and instant, and the run runs the start's revision and has not ended;
/// - after it, there is no first occurrence, the run has ended with the same revision, and the key still names `a`.
#[test]
fn the_run_s_end_marks_it_and_takes_its_first_occurrence_away() {
    let mut connection = with_a();
    let (space, run) = (shop(), a());
    let start = started("a", Some("order-42"));
    let read_both = |connection: &mut Connection| {
        let reading = read(connection).unwrap();
        (
            first_occurrence(&reading, &space, &run),
            run_of(&reading, &space, &run),
        )
    };

    let before = read_both(&mut connection);
    let writing = write(&mut connection).unwrap();
    let ended = run_ended(&writing, &space, &run);
    writing.commit().unwrap();
    let after = read_both(&mut connection);

    assert_eq!(
        before,
        (
            Ok(Some((Occurrence::Started(start.started), start.at))),
            Ok(Some((revision(), false)))
        )
    );
    assert_eq!(ended, Ok(()));
    assert_eq!(after, (Ok(None), Ok(Some((revision(), true)))));
    assert_eq!(
        named(&connection, &space, &start.workflow, &key("order-42")),
        Ok(Some(run))
    );
}

/// The runs that have not ended are read in every space, in the order of their spaces and then of their ids, each with its revision's digest, and a run that ended is left out.
///
/// Scenario: beside the run `a` of `shop`, the runs `c` and `b` are started in `shop`, and `z` in `depot` with a revision of its own, in that order; `a`'s end is made and committed; and the runs that have not ended are read.
///
/// Expected behavior:
/// - they are `z` of `depot` with its own revision, then `b` and `c` of `shop` with the start's, `b` first though it was started after `c`, and `a` is not among them.
#[test]
fn the_runs_that_have_not_ended_are_read_in_every_space_by_space_and_id() {
    let mut connection = with_a();
    let depot: Space = "depot".parse().unwrap();
    let own = Digest::from_sha256([9; 32]);
    let mut z = started("z", None);
    z.started.space = depot.clone();
    z.revision = own.clone();
    for (space, start_of) in [
        (shop(), started("c", None)),
        (shop(), started("b", None)),
        (depot.clone(), z),
    ] {
        assert_eq!(start(&mut connection, &space, &start_of), Ok(Keep::Kept));
    }
    let writing = write(&mut connection).unwrap();
    assert_eq!(run_ended(&writing, &shop(), &a()), Ok(()));
    writing.commit().unwrap();

    let reading = read(&mut connection).unwrap();

    assert_eq!(
        live_runs(&reading),
        Ok(vec![
            (depot, RunId("z".to_owned()), own),
            (shop(), RunId("b".to_owned()), revision()),
            (shop(), RunId("c".to_owned()), revision()),
        ])
    );
}

/// The reads of a run that is not kept are none.
///
/// Scenario: on a database in which only the run `a` is kept, the first occurrence and the digest of the run `b` are read.
///
/// Expected behavior:
/// - each is none.
#[test]
fn the_reads_of_no_run_kept_are_none() {
    let mut connection = with_a();
    let (space, run) = (shop(), RunId("b".to_owned()));

    let reading = read(&mut connection).unwrap();

    assert_eq!(
        (
            first_occurrence(&reading, &space, &run),
            run_of(&reading, &space, &run)
        ),
        (Ok(None), Ok(None))
    );
}

/// A first occurrence, an instant, a digest or an ended mark that cannot be read back as it was kept is unreadable.
///
/// Scenario: on the run `a`, with checks ignored, one at a time and then put back: its `started` is written as an object that is no occurrence; its instant as `noon`; its digest as `sha256:` alone; and its ended mark as 2. Each time, the read that gives it is asked.
///
/// Expected behavior:
/// - each is answered as unreadable.
#[test]
fn what_the_reads_cannot_read_back_is_unreadable() {
    let mut connection = with_a();
    let (space, run) = (shop(), a());
    connection
        .execute_batch("PRAGMA ignore_check_constraints = ON;")
        .unwrap();
    let mut answer = |planted: &str, first: bool| {
        let writing = write(&mut connection).unwrap();
        writing.execute_batch(planted).unwrap();
        let answer = if first {
            first_occurrence(&writing, &space, &run).map(|_| ())
        } else {
            run_of(&writing, &space, &run).map(|_| ())
        };
        drop(writing);
        answer
    };

    assert_eq!(
        [
            answer("UPDATE runs_started SET started = '{}';", true),
            answer("UPDATE runs_started SET at = 'noon';", true),
            answer("UPDATE runs_records SET digest = 'sha256:';", false),
            answer("UPDATE runs_records SET ended = 2;", false),
        ],
        [Err(NotRead::Unreadable); 4]
    );
}

/// A `started` is read back where its text nests as deep as [`nesting::DEEPEST`] and holds one occurrence alone, and is unreadable otherwise.
///
/// Scenario: on the run `a`, one at a time and then put back, its `started` is written as the occurrence of its start with an input of lists, each in the next, around the number 1: one list fewer than `nesting::DEEPEST`, so that the text nests `nesting::DEEPEST` deep; and `nesting::DEEPEST` lists, so that it nests one level more. Then as the kept text followed by a space and the same text again, and as the kept text followed by `x`. Each time, the run's first occurrence is read.
///
/// Expected behavior:
/// - the text that nests `nesting::DEEPEST` deep is read back as the start's own occurrence, with the instant of its start;
/// - the text that nests one level more, the two occurrences, and the occurrence followed by `x` are each answered as unreadable.
#[test]
fn a_started_nested_past_the_deepest_or_followed_by_more_is_unreadable() {
    let mut connection = with_a();
    let (space, run) = (shop(), a());
    let nested = |lists: usize| {
        let mut start = started("a", Some("order-42"));
        start.started.input =
            (0..lists).fold(serde_json::json!(1), |inner, _| serde_json::json!([inner]));
        let text = serde_json::to_string(&Occurrence::Started(start.started.clone())).unwrap();
        (text, start)
    };
    let (deepest, start) = nested(nesting::DEEPEST - 1);
    let (past, _) = nested(nesting::DEEPEST);
    let kept: String = connection
        .query_row("SELECT started FROM runs_started", [], |row| row.get(0))
        .unwrap();
    let mut answer = |planted: &str| {
        let writing = write(&mut connection).unwrap();
        writing
            .execute("UPDATE runs_started SET started = ?1", [planted])
            .unwrap();
        let answer = first_occurrence(&writing, &space, &run);
        drop(writing);
        answer
    };

    assert_eq!(
        [
            nesting::past(deepest.as_bytes(), nesting::DEEPEST).is_none(),
            nesting::past(past.as_bytes(), nesting::DEEPEST).is_some(),
        ],
        [true, true]
    );
    assert_eq!(
        answer(&deepest),
        Ok(Some((Occurrence::Started(start.started), start.at)))
    );
    assert_eq!(
        [
            answer(&past).map(|_| ()),
            answer(&format!("{kept} {kept}")).map(|_| ()),
            answer(&format!("{kept}x")).map(|_| ()),
        ],
        [Err(NotRead::Unreadable); 3]
    );
}
