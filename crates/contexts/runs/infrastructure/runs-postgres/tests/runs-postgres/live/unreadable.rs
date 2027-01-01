// SPDX-License-Identifier: Apache-2.0
//! What the tables hold and the port's calls cannot read back as it was kept is answered as unreadable by each call that reads it, and by no other: a row that this adapter could not have written, as another tool may write one, and a table or a column that is not as runs' moves made it.

use kept_live_runs::KeptLiveRuns;
use kept_runs::NotRead;

use super::kept;
use crate::answer::Answer;
use crate::answer::Answer::{Answered as Read, Unreadable as Not};
use crate::place::{database, run};
use crate::store::{planted, store};
use crate::walked::{at, kit};

/// What another tool writes, each one statement as [`placed`](crate::store::placed) reads it, and how the port's reads, and then its writes, are answered once it is written, in the orders of `Asks::reads` and `Asks::writes`.
type Case = (&'static [&'static str], [Answer; 6], [Answer; 7]);

/// Every read answers.
const READS: [Answer; 6] = [Read; 6];

/// Every write answers.
const WRITES: [Answer; 7] = [Read; 7];

/// What drops the check of the progress, which bounds what was given and what was taken.
const UNCHECKED: &str = "ALTER TABLE @runs_progress DROP CONSTRAINT runs_progress_check";

/// Asserts that, for each of `cases`, in a schema of its own as `kept` leaves it, each call answers as the case says once its rows are written.
fn hold(cases: &[Case]) {
    for (texts, reads, writes) in cases {
        let Some(place) = database("live_unreadable") else {
            return;
        };
        run(async {
            let (pool, tables) = store(&place).await;
            let asks = kept(&tables, &kit()).await;
            planted(&place, &pool, texts).await;

            assert_eq!(asks.reads(&tables).await, *reads, "{texts:?}");
            assert_eq!(asks.writes(&tables).await, *writes, "{texts:?}");
        });
    }
}

/// A row of a run, an occurrence or a progress that no call makes is answered as unreadable by each call that reads it, and by no other call.
///
/// Scenario: in a schema for each, as `kept` leaves it, another tool writes, with a table's check dropped where it must: `a`'s settlement as `[]`, its instant as `noon`, and its number as 0; `a`'s last given as 0 with none taken, and its last taken as one past its last given; no `started` of `a`; each record's number as 0; and `c`'s digest as one that is not written as deployments §1 writes one. Then each read and each write is asked.
///
/// Expected behavior:
/// - the settlement, its instant, its number and the `started`: `a`'s occurrences are unreadable;
/// - the progress: `a`'s occurrences, the live runs, and the settlement of `a`'s attempt and the message sent to `a`, each of which is numbered after the last given, are unreadable;
/// - the records' numbers: every write but the beat, which reads no record, is unreadable;
/// - the digest: the live runs are unreadable;
/// - every other call answers.
#[test]
fn a_live_run_that_the_adapter_cannot_read_is_answered_as_unreadable() {
    let occurrences = [Read, Not, Read, Read, Read, Read];
    let progress = [Not, Not, Read, Read, Read, Read];
    let recordings = [Read, Read, Read, Not, Read, Not, Read];
    hold(&[
        (
            &["UPDATE @runs_occurrences SET occurrence = '[]'"],
            occurrences,
            WRITES,
        ),
        (
            &["UPDATE @runs_occurrences SET at = 'noon'"],
            occurrences,
            WRITES,
        ),
        (
            &[
                "ALTER TABLE @runs_occurrences DROP CONSTRAINT runs_occurrences_number_check",
                "UPDATE @runs_occurrences SET number = 0 WHERE run = 'a'",
            ],
            occurrences,
            WRITES,
        ),
        (
            &[
                UNCHECKED,
                "UPDATE @runs_progress SET taken = 0, given = 0 WHERE run = 'a'",
            ],
            progress,
            recordings,
        ),
        (
            &[
                UNCHECKED,
                "UPDATE @runs_progress SET taken = given + 1 WHERE run = 'a'",
            ],
            progress,
            recordings,
        ),
        (
            &["DELETE FROM @runs_started WHERE run = 'a'"],
            occurrences,
            WRITES,
        ),
        (
            &[
                "ALTER TABLE @runs_records DROP CONSTRAINT runs_records_number_check",
                "UPDATE @runs_records SET number = 0",
            ],
            READS,
            [Not, Not, Not, Not, Not, Not, Read],
        ),
        (
            &[
                "ALTER TABLE @runs_records DROP CONSTRAINT runs_records_digest_check",
                "UPDATE @runs_records SET digest = 'sha256:' WHERE run = 'c'",
            ],
            [Not, Read, Read, Read, Read, Read],
            WRITES,
        ),
    ]);
}

/// A row of an attempt or a timer that no call makes is answered as unreadable by each call that reads it, and by no other call.
///
/// Scenario: in a schema for each, as `kept` leaves it, another tool writes, with a table's check dropped where it must: the text of `a`'s attempt at `again` as `{`, the instant of its hand-out as `noon`, its ready instant and its first limit's as thirty characters that name no instant and come after noon, and its first limit as `Lost`; the text of `c`'s attempt at `again`, which a worker holds, as `{`, and the instant of its hand-out as `noon`; an instant of thirty characters that names none for `b`'s first timer; and a run whose space is not written as a space is, with an attempt and a timer of it. Then each read and each write is asked.
///
/// Expected behavior:
/// - `again`'s text: the ready attempts and the attempt are unreadable; the instant of its hand-out: the attempt is; its ready instant: the ready attempts are, whose next it is; its first limit's instant, and its first limit: the limits are;
/// - `c`'s text, and the instant of its hand-out: its beat is unreadable;
/// - the timer's instant: the timers are unreadable;
/// - the space: the live runs, the timers and the limits, the reads of every space, are unreadable;
/// - every other call answers.
#[test]
fn a_live_attempt_or_timer_that_the_adapter_cannot_read_is_answered_as_unreadable() {
    let beat = [Read, Read, Read, Read, Read, Read, Not];
    hold(&[
        (
            &["UPDATE @runs_attempts SET attempt = '{' WHERE run = 'a' AND key LIKE '%again%'"],
            [Read, Read, Read, Not, Not, Read],
            WRITES,
        ),
        (
            &[
                "UPDATE @runs_attempts SET handed_out_at = 'noon' WHERE run = 'a' AND key LIKE '%again%'",
            ],
            [Read, Read, Read, Read, Not, Read],
            WRITES,
        ),
        (
            &[
                "UPDATE @runs_attempts SET ready_at = '2026-12-24T12:00:0X.000000000Z' WHERE run = 'a' AND key LIKE '%again%'",
            ],
            [Read, Read, Read, Not, Read, Read],
            WRITES,
        ),
        (
            &[
                "UPDATE @runs_attempts SET first_limit_at = '2026-12-24T12:00:0X.000000000Z' WHERE run = 'a' AND key LIKE '%again%'",
            ],
            [Read, Read, Read, Read, Read, Not],
            WRITES,
        ),
        (
            &[
                "ALTER TABLE @runs_attempts DROP CONSTRAINT runs_attempts_first_limit_check",
                "UPDATE @runs_attempts SET first_limit = 'Lost' WHERE run = 'a' AND key LIKE '%again%'",
            ],
            [Read, Read, Read, Read, Read, Not],
            WRITES,
        ),
        (
            &["UPDATE @runs_attempts SET attempt = '{' WHERE run = 'c' AND key LIKE '%again%'"],
            READS,
            beat,
        ),
        (
            &[
                "UPDATE @runs_attempts SET handed_out_at = 'noon' WHERE run = 'c' AND key LIKE '%again%'",
            ],
            READS,
            beat,
        ),
        (
            &[
                "UPDATE @runs_timers SET at = '2026-12-24T12:00:0X.000000000Z' WHERE key LIKE '%early%'",
            ],
            [Read, Read, Not, Read, Read, Read],
            WRITES,
        ),
        (
            &[
                "INSERT INTO @runs_records SELECT 'Shop!', run, digest, number, ended FROM @runs_records WHERE run = 'c'",
                "INSERT INTO @runs_attempts SELECT 'Shop!', key, run, kind, version, ready_at, handed_out_at, ended, first_limit, first_limit_at, attempt FROM @runs_attempts WHERE run = 'c'",
                "INSERT INTO @runs_timers SELECT 'Shop!', 'c', key, at FROM @runs_timers WHERE key LIKE '%early%'",
            ],
            [Not, Read, Not, Read, Read, Not],
            WRITES,
        ),
    ]);
}

/// The next instant after the one asked for, where it is not an instant, is unreadable, as one that came is.
///
/// Scenario: in a schema as `kept` leaves it, another tool writes thirty characters that name no instant and come after noon for `b`'s first timer, and for the first limits of `c`'s attempts; the timers and the limits that came by noon are asked for, neither of which came.
///
/// Expected behavior:
/// - both are unreadable.
#[test]
fn a_next_instant_that_the_adapter_cannot_read_is_unreadable() {
    let Some(place) = database("live_next") else {
        return;
    };
    run(async {
        let (pool, tables) = store(&place).await;
        kept(&tables, &kit()).await;
        let texts = [
            "UPDATE @runs_timers SET at = '2026-12-24T12:00:0X.000000000Z' WHERE key LIKE '%early%'",
            "UPDATE @runs_attempts SET first_limit_at = '2026-12-24T12:00:0X.000000000Z' WHERE run = 'c'",
        ];
        planted(&place, &pool, &texts).await;

        assert_eq!(
            (tables.timers(at(0)).await, tables.limits(at(0)).await),
            (Err(NotRead::Unreadable), Err(NotRead::Unreadable))
        );
    });
}

/// A call of the port over a table or a column that is not as runs' moves made it answers that what is kept cannot be read, each time it is asked.
///
/// Scenario: in a schema for each, as `kept` leaves it, another tool drops the four tables of live runs; drops the column of the attempts' texts; and lets an attempt's first limit be none, and writes none. Then each read and each write is asked, twice.
///
/// Expected behavior:
/// - the tables: every call is unreadable;
/// - the column of the texts: the ready attempts, the attempt and the limits, the two steps, one of which opens attempts and the other clears them, and the beat are unreadable;
/// - the first limits: the limits and the beat are unreadable;
/// - every other call answers, and the second time each answers as the first.
#[test]
fn a_live_call_over_what_is_not_as_the_moves_made_it_is_unreadable_each_time() {
    let cases: [Case; 3] = [
        (
            &["DROP TABLE @runs_occurrences, @runs_progress, @runs_attempts, @runs_timers"],
            [Not; 6],
            [Not; 7],
        ),
        (
            &["ALTER TABLE @runs_attempts DROP COLUMN attempt"],
            [Read, Read, Read, Not, Not, Not],
            [Not, Not, Read, Read, Read, Read, Not],
        ),
        (
            &[
                "ALTER TABLE @runs_attempts ALTER first_limit DROP NOT NULL",
                "UPDATE @runs_attempts SET first_limit = NULL",
            ],
            [Read, Read, Read, Read, Read, Not],
            [Read, Read, Read, Read, Read, Read, Not],
        ),
    ];
    for (texts, reads, writes) in cases {
        let Some(place) = database("live_not_as_made") else {
            return;
        };
        run(async {
            let (pool, tables) = store(&place).await;
            let asks = kept(&tables, &kit()).await;
            planted(&place, &pool, texts).await;

            for time in ["first", "second"] {
                assert_eq!(asks.reads(&tables).await, reads, "{texts:?}, {time}");
                assert_eq!(asks.writes(&tables).await, writes, "{texts:?}, {time}");
            }
        });
    }
}
