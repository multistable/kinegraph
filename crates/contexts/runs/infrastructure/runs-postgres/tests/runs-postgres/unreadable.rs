// SPDX-License-Identifier: Apache-2.0
//! What the tables hold and the adapter cannot read back as it was kept is answered as unreadable by each call that reads it, and never panics the adapter: a row that this adapter could not have written, as another tool may write one, and a table, a column or a type that is not as runs' moves made it.

use kept_runs::{KeptRuns, NotRead};

use crate::answer::Answer;
use crate::answer::Answer::{Answered as Read, Unreadable as Not};
use crate::answers::answers;
use crate::made::{numbered, shop, start};
use crate::place::{database, run};
use crate::store::{planted, run_of, store};

/// What another tool writes, each one statement as [`placed`](crate::store::placed) reads it, and what each call of [`answers`] then answers.
type Case = (&'static [&'static str], [Answer; 6]);

/// Asserts that, for each of `cases`, in a schema of its own in which the run `a` was started in `shop` with the key `order-42`, each call answers as the case says once its rows are written.
fn hold(cases: &[Case]) {
    for (texts, expected) in cases {
        let Some(place) = database("unreadable") else {
            return;
        };
        run(async {
            let (pool, tables) = store(&place).await;
            let kept = tables.start(&shop(), &start("a", Some("order-42"))).await;
            assert!(kept.is_ok(), "{kept:?}");
            planted(&place, &pool, texts).await;

            assert_eq!(answers(&tables).await, *expected, "{texts:?}");
        });
    }
}

/// A row of a record or a part that no start or write makes is answered as unreadable by each call that reads it, and by no other call.
///
/// Scenario: in a schema for each, in which the run `a` was started with a key, another tool writes, with a table's check dropped where it must: a record's number of 0, and one of −1; a part's `changed` of 0; and a digest that is not written as deployments §1 writes one. Then the adapter is asked the run that the key names, the record of `a`, what the start of `a` was kept with, the starts of pending runs, a start with the same key, and a write of `a`.
///
/// Expected behavior:
/// - each number: the record, the starts of pending runs, and the write are unreadable;
/// - the part's `changed`: the record is unreadable;
/// - the digest: what the start was kept with is unreadable;
/// - every other call answers.
#[test]
fn a_row_that_the_adapter_cannot_read_is_answered_as_unreadable() {
    hold(&[
        (
            &[
                "ALTER TABLE @runs_records DROP CONSTRAINT runs_records_number_check",
                "UPDATE @runs_records SET number = 0",
            ],
            [Read, Not, Read, Not, Read, Not],
        ),
        (
            &[
                "ALTER TABLE @runs_records DROP CONSTRAINT runs_records_number_check",
                "UPDATE @runs_records SET number = -1",
            ],
            [Read, Not, Read, Not, Read, Not],
        ),
        (
            &[
                "ALTER TABLE @runs_parts DROP CONSTRAINT runs_parts_changed_check",
                "UPDATE @runs_parts SET changed = 0",
            ],
            [Read, Not, Read, Read, Read, Read],
        ),
        (
            &[
                "ALTER TABLE @runs_records DROP CONSTRAINT runs_records_digest_check",
                "UPDATE @runs_records SET digest = 'sha256:'",
            ],
            [Read, Read, Not, Read, Read, Read],
        ),
    ]);
}

/// A part whose `changed` is below 1 is answered as unreadable whatever number the parts are asked past, and is not left out.
///
/// Scenario: the run `a` is kept and its record is numbered 3; another tool writes a token of it changed at 0, the table's check dropped; the record is asked for past 1, and past 3.
///
/// Expected behavior:
/// - past 1, it is unreadable;
/// - past 3, the record's number, no part is read, and it is the number alone.
#[test]
fn a_part_changed_below_1_is_unreadable_past_any_number() {
    let Some(place) = database("changed_below") else {
        return;
    };
    run(async {
        let (pool, tables) = store(&place).await;
        let (space, a) = (shop(), run_of("a"));
        tables.start(&space, &start("a", None)).await.unwrap();
        planted(
            &place,
            &pool,
            &[
                "UPDATE @runs_records SET number = 3",
                "ALTER TABLE @runs_parts DROP CONSTRAINT runs_parts_changed_check",
                "INSERT INTO @runs_parts VALUES ('shop', 'a', 'tokens', 't', '0', 0, '{}')",
            ],
        )
        .await;

        let past_1 = tables.parts(&space, &a, Some(numbered(1))).await;
        let past_3 = tables.parts(&space, &a, Some(numbered(3))).await;

        assert_eq!(past_1, Err(NotRead::Unreadable));
        assert_eq!(
            past_3.map(|record| record.map(|record| (record.number, record.parts.len()))),
            Ok(Some((numbered(3), 0)))
        );
    });
}

/// A start's row that no start or write makes is answered as unreadable by each call that reads it, and by no other call.
///
/// Scenario: in a schema for each, in which the run `a` was started with a key, another tool writes, with a table's reference dropped where it must: a start's `started` that is no occurrence, and one that is a `timer_fired`; a start's instant that is no instant; no `started` of the live run; no record of the live run; and a run's space, in its record and its `started`, that is not written as a space is. Then the adapter is asked what [`answers`] asks.
///
/// Expected behavior:
/// - each `started`, and the `started` that is not there: what the start was kept with is unreadable;
/// - the instant: what the start was kept with, and the starts of pending runs, are unreadable;
/// - the record that is not there, and the space: the starts of pending runs are unreadable;
/// - every other call answers.
#[test]
fn a_start_that_the_adapter_cannot_read_is_answered_as_unreadable() {
    hold(&[
        (
            &["UPDATE @runs_started SET started = '{}'"],
            [Read, Read, Not, Read, Read, Read],
        ),
        (
            &[
                "UPDATE @runs_started SET started = '{\"occurrence\":\"timer_fired\",\"key\":\"a/wait\"}'",
            ],
            [Read, Read, Not, Read, Read, Read],
        ),
        (
            &["UPDATE @runs_started SET at = 'noon'"],
            [Read, Read, Not, Not, Read, Read],
        ),
        (
            &["DELETE FROM @runs_started"],
            [Read, Read, Not, Read, Read, Read],
        ),
        (
            &[
                "ALTER TABLE @runs_started DROP CONSTRAINT runs_started_space_run_fkey",
                "ALTER TABLE @runs_keys DROP CONSTRAINT runs_keys_space_run_fkey",
                "DELETE FROM @runs_parts",
                "DELETE FROM @runs_records",
            ],
            [Read, Read, Read, Not, Read, Read],
        ),
        (
            &[
                "ALTER TABLE @runs_started DROP CONSTRAINT runs_started_space_run_fkey",
                "INSERT INTO @runs_records SELECT 'Shop!', run, digest, number, ended FROM @runs_records",
                "INSERT INTO @runs_started SELECT 'Shop!', run, started, at FROM @runs_started",
            ],
            [Read, Read, Read, Not, Read, Read],
        ),
    ]);
}

/// A call over a table, a column or a type that is not as runs' moves made it answers that what is kept cannot be read, each time it is asked.
///
/// Scenario: in a schema for each, in which the run `a` was started with a key, another tool drops the nine tables; drops the schema; drops the column of the parts' texts; makes that of the keys' runs of bytes; lets a part's text be none, and writes none; and makes the ended mark of whole numbers. Then the adapter is asked what [`answers`] asks, twice.
///
/// Expected behavior:
/// - the tables, and the schema: each call is unreadable;
/// - the parts' column: the record and the write are unreadable;
/// - the keys' runs: the run that the key names, and the start, are unreadable;
/// - the part's text: the record is unreadable;
/// - the ended mark: what the start was kept with, and the write, are unreadable;
/// - every other call answers, and the second time each answers as the first.
#[test]
fn a_call_over_what_is_not_as_the_moves_made_it_is_unreadable_each_time() {
    let cases: [Case; 6] = [
        (
            &[
                "DROP TABLE @runs_runner, @runs_timers, @runs_attempts, @runs_progress, @runs_occurrences, @runs_parts, @runs_started, @runs_keys, @runs_records",
            ],
            [Not; 6],
        ),
        (&["DROP SCHEMA # CASCADE"], [Not; 6]),
        (
            &["ALTER TABLE @runs_parts DROP COLUMN text"],
            [Read, Not, Read, Read, Read, Not],
        ),
        (
            &[
                "ALTER TABLE @runs_keys DROP CONSTRAINT runs_keys_space_run_fkey",
                "ALTER TABLE @runs_keys ALTER run TYPE bytea USING ''",
            ],
            [Not, Read, Read, Read, Not, Read],
        ),
        (
            &[
                "ALTER TABLE @runs_parts ALTER text DROP NOT NULL",
                "UPDATE @runs_parts SET text = NULL",
            ],
            [Read, Not, Read, Read, Read, Read],
        ),
        (
            &["ALTER TABLE @runs_records ALTER ended TYPE bigint USING 0"],
            [Read, Read, Not, Read, Read, Not],
        ),
    ];
    for (texts, expected) in cases {
        let Some(place) = database("not_as_made") else {
            return;
        };
        run(async {
            let (pool, tables) = store(&place).await;
            let kept = tables.start(&shop(), &start("a", Some("order-42"))).await;
            assert!(kept.is_ok(), "{kept:?}");
            planted(&place, &pool, texts).await;

            assert_eq!(answers(&tables).await, expected, "{texts:?}");
            assert_eq!(answers(&tables).await, expected, "{texts:?}, again");
        });
    }
}
