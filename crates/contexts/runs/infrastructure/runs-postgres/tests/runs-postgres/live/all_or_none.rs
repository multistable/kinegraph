// SPDX-License-Identifier: Apache-2.0
//! Each write of the port is kept all of it or none of it: where the database refuses a statement of any of the tables that it writes, and where the connection is lost at the commit, when the adapter is not told which.

use postgres::Pool;

use super::{WRITES, Write, kept};
use crate::all_or_none::{REFUSING, Refuses, refusing, through};
use crate::answer::Answer;
use crate::losing::Lost;
use crate::place::{Place, database, run};
use crate::store::{planted, store, texts};
use crate::walked::kit;

/// Returns every row of runs' tables in the schema of `place`, each as its table's name and its columns' values, in the order of those texts.
async fn every_row(place: &Place, pool: &Pool) -> Vec<String> {
    let of = [
        "records",
        "keys",
        "started",
        "parts",
        "occurrences",
        "progress",
        "attempts",
        "timers",
        "runner",
    ]
    .map(|table| {
        format!("SELECT '{table} ' || to_jsonb(held)::text AS row FROM @runs_{table} AS held")
    });
    texts(
        place,
        pool,
        &format!("{} ORDER BY row", of.join(" UNION ALL ")),
    )
    .await
}

/// Returns the tables that `write` writes.
fn written(write: Write) -> &'static [&'static str] {
    match write {
        Write::Step => &[
            "runs_attempts",
            "runs_timers",
            "runs_progress",
            "runs_parts",
            "runs_records",
        ],
        Write::Ending => &[
            "runs_progress",
            "runs_parts",
            "runs_records",
            "runs_started",
            "runs_occurrences",
            "runs_timers",
            "runs_attempts",
        ],
        Write::HandOut => &["runs_parts", "runs_records", "runs_attempts"],
        Write::Settlement => &["runs_occurrences", "runs_progress", "runs_attempts"],
        Write::Firing => &["runs_timers", "runs_occurrences", "runs_progress"],
        Write::Message => &["runs_occurrences", "runs_progress"],
        Write::Beat => &["runs_attempts"],
    }
}

/// A write that the database refuses at any of the tables that it writes keeps nothing.
///
/// Scenario: for each write of the port, in a schema of its own as `kept` leaves it, each table that the write writes is given in turn a trigger that refuses every statement that writes it; the write is made, every row of runs' tables is read, and the trigger is dropped. Then the write is made with no trigger, and the rows are read again.
///
/// Expected behavior:
/// - each time the write is unavailable, and every row is as it was before it;
/// - with no trigger, it is made, and the rows are others.
#[test]
fn a_live_write_that_the_database_refuses_at_any_table_keeps_nothing() {
    for write in WRITES {
        let Some(place) = database("live_refused") else {
            return;
        };
        run(async {
            let (pool, tables) = store(&place).await;
            planted(&place, &pool, &[REFUSING]).await;
            let asks = kept(&tables, &kit()).await;
            let before = every_row(&place, &pool).await;
            for table in written(write) {
                refusing(&place, &pool, table, Refuses::Every).await;
                let answer = asks.made(&tables, write).await;
                let left = every_row(&place, &pool).await;
                refusing(&place, &pool, table, Refuses::None).await;

                assert_eq!(answer, Answer::Unavailable, "{write:?} {table}");
                assert_eq!(left, before, "{write:?} {table}");
            }

            assert_eq!(asks.made(&tables, write).await, Answer::Answered);
            assert_ne!(every_row(&place, &pool).await, before, "{write:?}");
        });
    }
}

/// A write whose connection is lost at its commit is kept whole or not at all, and is answered as unavailable either way.
///
/// Scenario: for each write of the port, in a schema of its own as `kept` leaves it, the write is made, and every row of runs' tables is read before it and after it. Then in a schema for each, as `kept` leaves it, the write is made through a listener that loses the connection before the commit is passed on, or once the database has answered it and before the answer is passed on, and every row is read through another connection.
///
/// Expected behavior:
/// - each time the write answers that it is unavailable;
/// - lost before the commit, every row is as it was before the write; lost after it, every row is as the write that was answered leaves it.
#[test]
fn a_live_write_whose_commit_is_not_answered_is_kept_whole_or_not_at_all() {
    for write in WRITES {
        let Some(place) = database("live_made") else {
            return;
        };
        let (before, after) = run(async {
            let (pool, tables) = store(&place).await;
            let asks = kept(&tables, &kit()).await;
            let before = every_row(&place, &pool).await;
            assert_eq!(asks.made(&tables, write).await, Answer::Answered);
            (before, every_row(&place, &pool).await)
        });
        assert_ne!(before, after, "{write:?}");
        for (lost, left) in [
            (Lost::BeforeTheCommit, &before),
            (Lost::AfterTheCommit, &after),
        ] {
            let Some(place) = database("live_lost") else {
                return;
            };
            run(async {
                let (pool, tables) = store(&place).await;
                let asks = kept(&tables, &kit()).await;
                let losing = through(&place, lost).await;

                assert_eq!(
                    asks.made(&losing, write).await,
                    Answer::Unavailable,
                    "{write:?} {lost:?}"
                );
                assert_eq!(&every_row(&place, &pool).await, left, "{write:?} {lost:?}");
            });
        }
    }
}
