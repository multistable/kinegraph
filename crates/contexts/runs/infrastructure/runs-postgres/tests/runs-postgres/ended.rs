// SPDX-License-Identifier: Apache-2.0
//! A run's end leaves in the tables nothing that the run went on from: no `started`, no occurrence, no timer, no progress, and its attempts' keys and marks with no text; its key and its record stay, and every other run's rows are as they were.

use kept_runs::{Keep, KeptRuns};
use kept_starts::KeptStarts;
use postgres::Pool;

use crate::made::{key, orders, part, shop, start, write};
use crate::place::{Place, database, run};
use crate::store::{planted, run_of, store, texts};

/// An instant as a statement compares it, with nine digits of a fraction.
const COMPARED: &str = "2026-12-23T12:00:00.000000000Z";

/// Writes in the schema of `place`, as another tool does, what the live run `run` of `shop` goes on from: an occurrence, its progress, a timer, and two attempts, one waiting and one handed out and ended.
async fn made_live(place: &Place, pool: &Pool, run: &str) {
    let attempt = |key: &str, marks: &str| {
        format!(
            "INSERT INTO @runs_attempts VALUES ('shop', '{run}/{key}', '{run}', 'shop.pay', '1', \
             '{COMPARED}', {marks}, 'wait', '{COMPARED}', '{{}}')"
        )
    };
    let texts = [
        format!("INSERT INTO @runs_occurrences VALUES ('shop', '{run}', 2, 'noon', '{{}}')"),
        format!("INSERT INTO @runs_progress VALUES ('shop', '{run}', 1, 2)"),
        format!("INSERT INTO @runs_timers VALUES ('shop', '{run}', 't', '{COMPARED}')"),
        attempt("waiting", "NULL, false"),
        attempt("settled", &format!("'{COMPARED}', true")),
    ];
    planted(place, pool, &texts.each_ref().map(String::as_str)).await;
}

/// Returns what the tables hold of the run `run` of `shop` beyond its parts: a line for its record's number and mark, and one for each row of what it goes on from.
async fn rows_of(place: &Place, pool: &Pool, run: &str) -> Vec<String> {
    let of = format!("WHERE space = 'shop' AND run = '{run}'");
    texts(
        place,
        pool,
        &format!(
            "SELECT 'record ' || number || ' ' || ended FROM @runs_records {of} \
             UNION ALL SELECT 'key' FROM @runs_keys {of} \
             UNION ALL SELECT 'started' FROM @runs_started {of} \
             UNION ALL SELECT 'occurrence ' || number FROM @runs_occurrences {of} \
             UNION ALL SELECT 'progress ' || taken || ' ' || given FROM @runs_progress {of} \
             UNION ALL SELECT 'timer ' || key FROM @runs_timers {of} \
             UNION ALL (SELECT 'attempt ' || key || ' ' || (handed_out_at IS NOT NULL) || ' ' \
             || ended || ' ' || coalesce(attempt, 'none') FROM @runs_attempts {of} ORDER BY key)"
        ),
    )
    .await
}

/// The write that ends a run takes away what it goes on from, and leaves its record, its key, and its attempts' keys and marks.
///
/// Scenario: the runs `a` and `b` are each kept with a key, and another tool writes for each an occurrence, a progress, a timer, and two attempts, one that waits and one handed out and ended; a write numbered 2 ends `a`; then the rows of both are read, with the run that `a`'s key names, what each start was kept with, and the starts of pending runs.
///
/// Expected behavior:
/// - `a` holds its record, numbered 2 and ended, its key, and its two attempts with their marks and no text, and nothing else;
/// - its key still names it, its start is read back as none, and it is not among the starts of pending runs;
/// - `b` holds every row that it held, and its start is read back.
#[test]
fn a_run_s_end_clears_what_it_goes_on_from() {
    let Some(place) = database("ended") else {
        return;
    };
    run(async {
        let (pool, tables) = store(&place).await;
        let (space, a, b) = (shop(), run_of("a"), run_of("b"));
        for run in ["a", "b"] {
            let kept = tables.start(&space, &start(run, Some(run))).await;
            assert_eq!(kept, Ok(Keep::Kept));
            made_live(&place, &pool, run).await;
        }
        let before = rows_of(&place, &pool, "b").await;
        let mut ending = write(2, vec![part("run", "", "", 2)]);
        ending.ends = true;

        let ended = tables.write(&space, &a, &ending).await;

        assert_eq!(ended, Ok(()));
        assert_eq!(
            rows_of(&place, &pool, "a").await,
            [
                "record 2 true",
                "key",
                "attempt a/settled true true none",
                "attempt a/waiting false false none",
            ]
        );
        let pending: Vec<_> = (tables.pending().await.unwrap().into_iter())
            .map(|pending| pending.run)
            .collect();
        assert_eq!(
            (
                tables.named(&space, &orders(), &key("a")).await,
                tables.written(&space, &a).await,
                pending,
            ),
            (Ok(Some(a)), Ok(None), vec![b.clone()])
        );
        assert_eq!(
            (before.len(), rows_of(&place, &pool, "b").await),
            (8, before)
        );
        assert!(matches!(tables.written(&space, &b).await, Ok(Some(_))));
    });
}

/// A start whose record's first write ends its run leaves the run ended, with nothing that it goes on from.
///
/// Scenario: a start of `a` with a key, whose first write ends the run, is kept, and its rows are read.
///
/// Expected behavior:
/// - it is kept, and `a` holds its record, numbered 1 and ended, and its key, and nothing else.
#[test]
fn a_start_whose_first_write_ends_its_run_leaves_no_started() {
    let Some(place) = database("ended_at_start") else {
        return;
    };
    run(async {
        let (pool, tables) = store(&place).await;
        let mut ending = start("a", Some("a"));
        ending.record.ends = true;

        assert_eq!(tables.start(&shop(), &ending).await, Ok(Keep::Kept));
        assert_eq!(rows_of(&place, &pool, "a").await, ["record 1 true", "key"]);
    });
}
