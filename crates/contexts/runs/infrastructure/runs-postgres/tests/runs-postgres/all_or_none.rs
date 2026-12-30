// SPDX-License-Identifier: Apache-2.0
//! A start and a write of a record are each kept all of it or none of it: where the database refuses a statement of any of the tables that they write, and where the connection is lost at the commit, when the adapter is not told which; and what the same call again is then answered.

use std::sync::Arc;

use kept_runs::{Keep, KeptParts, KeptRuns, NotKept};
use kinegraph_runs_postgres::Tables;
use postgres::Pool;
use runs::record::RecordWrite;

use crate::losing::{Lost, losing};
use crate::made::{as_started, key, numbered, orders, part, shop, start, write};
use crate::place::{Place, database, run};
use crate::store::{planted, run_of, store, texts};

/// Returns the adapter over the database of `place`, reached through a listener that loses its connection as `lost` says at the commit of its first call: the second of the connection, since the ask whether a live write is in flight goes before it with a commit of its own.
pub(crate) async fn through(place: &Place, lost: Lost) -> Tables {
    let through = losing(place, lost, 2).await;
    Tables::new(Arc::new(Pool::new(&through).unwrap()))
}

/// Returns the write numbered 2 of a run's own fields and a firing, which does not end the run, and the record that it leaves.
fn second() -> (RecordWrite, KeptParts) {
    let parts = vec![
        part("firings", "pay []", "pay []", 2),
        part("run", "", "", 2),
    ];
    let record = KeptParts {
        number: numbered(2),
        parts: parts.clone(),
    };
    (write(2, parts), record)
}

/// A start whose connection is lost at its commit is kept whole or not at all, and the same start again says which: with a key, it is answered with its run where it was kept; with none, it is unavailable, since its run is kept already.
///
/// Scenario: in a schema for each, a start of `a`, with a key and with none, is kept through a listener that passes the bytes of its connection on, and that loses the connection before the commit is passed on, or once the database has answered it and before the answer is passed on; then through another adapter, which reaches the database itself, the record of `a` and the run that the key names are asked for, the same start is kept again, and the record is asked for again.
///
/// Expected behavior:
/// - each time the start answers that it is unavailable;
/// - lost before the commit, `a` is not kept and the key names no run, and the same start again is kept;
/// - lost after it, the record of `a` is as its start keeps it and the key names `a`, and the same start again is answered with `a` where it has a key, and is unavailable where it has none;
/// - the record is as its start keeps it in the end.
#[test]
fn a_start_whose_commit_is_not_answered_is_kept_whole_or_not_at_all() {
    for (lost, keyed, again) in [
        (Lost::BeforeTheCommit, Some("order-42"), Ok(Keep::Kept)),
        (Lost::BeforeTheCommit, None, Ok(Keep::Kept)),
        (
            Lost::AfterTheCommit,
            Some("order-42"),
            Ok(Keep::Named(run_of("a"))),
        ),
        (Lost::AfterTheCommit, None, Err(NotKept::Unavailable)),
    ] {
        let Some(place) = database("lost_start") else {
            return;
        };
        run(async {
            let (_, tables) = store(&place).await;
            let (space, a) = (shop(), start("a", keyed));

            let kept = through(&place, lost).await.start(&space, &a).await;
            let record = tables.parts(&space, &run_of("a"), None).await;
            let named = tables.named(&space, &orders(), &key("order-42")).await;
            let answered = tables.start(&space, &a).await;
            let left = tables.parts(&space, &run_of("a"), None).await;

            let was_kept = match lost {
                Lost::BeforeTheCommit => None,
                Lost::AfterTheCommit => Some(as_started()),
            };
            let expected = was_kept.as_ref().and(keyed).map(|_| run_of("a"));
            assert_eq!(kept, Err(NotKept::Unavailable), "{lost:?} {keyed:?}");
            assert_eq!(
                (record, named),
                (Ok(was_kept), Ok(expected)),
                "{lost:?} {keyed:?}"
            );
            assert_eq!(
                (answered, left),
                (again, Ok(Some(as_started()))),
                "{lost:?} {keyed:?}"
            );
        });
    }
}

/// A write whose connection is lost at its commit is kept whole or not at all, and the same write again is answered as made.
///
/// Scenario: in a schema for each, the run `a` is kept, and its write numbered 2 is made through a listener that loses the connection before the commit is passed on, or once the database has answered it; then through another adapter, which reaches the database itself, the record is asked for, the same write is made again, and the record is asked for again.
///
/// Expected behavior:
/// - each time the write answers that it is unavailable;
/// - lost before the commit, the record is as its start kept it; lost after it, it is as the write leaves it;
/// - the same write again is answered as made, and the record is then as the write leaves it.
#[test]
fn a_write_whose_commit_is_not_answered_is_kept_whole_or_not_at_all() {
    for lost in [Lost::BeforeTheCommit, Lost::AfterTheCommit] {
        let Some(place) = database("lost_write") else {
            return;
        };
        run(async {
            let (_, tables) = store(&place).await;
            let (space, a) = (shop(), run_of("a"));
            tables.start(&space, &start("a", None)).await.unwrap();
            let (second, after) = second();

            let kept = through(&place, lost).await.write(&space, &a, &second).await;
            let record = tables.parts(&space, &a, None).await;
            let again = tables.write(&space, &a, &second).await;
            let left = tables.parts(&space, &a, None).await;

            let stands = match lost {
                Lost::BeforeTheCommit => as_started(),
                Lost::AfterTheCommit => after.clone(),
            };
            assert_eq!(kept, Err(NotKept::Unavailable), "{lost:?}");
            assert_eq!(
                (record, again, left),
                (Ok(Some(stands)), Ok(()), Ok(Some(after))),
                "{lost:?}"
            );
        });
    }
}

/// Makes `table` refuse every statement that writes it, in the schema of `place`, or lets it take them again.
pub(crate) async fn refusing(place: &Place, pool: &Pool, table: &str, refuses: Refuses) {
    let text = match refuses {
        Refuses::Every => format!(
            "CREATE TRIGGER refused BEFORE INSERT OR UPDATE OR DELETE ON @{table} \
             FOR EACH STATEMENT EXECUTE FUNCTION @refusing()"
        ),
        Refuses::None => format!("DROP TRIGGER refused ON @{table}"),
    };
    planted(place, pool, &[&text]).await;
}

/// What a table refuses.
#[derive(Clone, Copy)]
pub(crate) enum Refuses {
    /// Every statement that writes it.
    Every,
    /// None.
    None,
}

/// What another tool writes so that a table may be made to refuse every statement that writes it.
pub(crate) const REFUSING: &str = "CREATE FUNCTION @refusing() RETURNS trigger LANGUAGE plpgsql \
                        AS $$ BEGIN RAISE EXCEPTION 'refused'; END $$";

/// A start that the database refuses at any of its tables keeps nothing of it, its key neither.
///
/// Scenario: a start of `a` with a key is kept in a schema whose tables of the keys, the records, the starts and the parts are each given in turn a trigger that refuses every statement that writes it; after each, the record of `a` and the run that the key names are asked for, and the trigger is dropped. Then the start is kept.
///
/// Expected behavior:
/// - each time the start is unavailable, `a` is not kept and the key names no run;
/// - with no trigger, it is kept.
#[test]
fn a_start_that_the_database_refuses_at_any_table_keeps_nothing() {
    let Some(place) = database("refused_start") else {
        return;
    };
    run(async {
        let (pool, tables) = store(&place).await;
        planted(&place, &pool, &[REFUSING]).await;
        let (space, a) = (shop(), start("a", Some("order-42")));
        for table in ["runs_keys", "runs_records", "runs_started", "runs_parts"] {
            refusing(&place, &pool, table, Refuses::Every).await;
            let kept = tables.start(&space, &a).await;
            let record = tables.parts(&space, &run_of("a"), None).await;
            let named = tables.named(&space, &orders(), &key("order-42")).await;
            refusing(&place, &pool, table, Refuses::None).await;

            assert_eq!(
                (kept, record, named),
                (Err(NotKept::Unavailable), Ok(None), Ok(None)),
                "{table}"
            );
        }

        assert_eq!(tables.start(&space, &a).await, Ok(Keep::Kept));
    });
}

/// A write that ends a run, and that the database refuses at any of the tables that it writes, keeps nothing of it, and the run has not ended.
///
/// Scenario: the run `a` is kept, and a write numbered 2 that ends it, with a firing, is made in a schema whose tables of the records, the parts, the starts, the occurrences, the timers, the progress and the attempts are each given in turn a trigger that refuses every statement that writes it; after each, the record of `a` is asked for, and its ended mark and its `started` are read, and the trigger is dropped. Then the write is made.
///
/// Expected behavior:
/// - each time the write is unavailable, the record is as its start kept it, the run has not ended, and its `started` is there;
/// - with no trigger, it is made.
#[test]
fn a_write_that_the_database_refuses_at_any_table_keeps_nothing() {
    let Some(place) = database("refused_write") else {
        return;
    };
    run(async {
        let (pool, tables) = store(&place).await;
        planted(&place, &pool, &[REFUSING]).await;
        let (space, a) = (shop(), run_of("a"));
        tables.start(&space, &start("a", None)).await.unwrap();
        let (mut ending, _) = second();
        ending.ends = true;
        for table in [
            "runs_records",
            "runs_parts",
            "runs_started",
            "runs_occurrences",
            "runs_timers",
            "runs_progress",
            "runs_attempts",
        ] {
            refusing(&place, &pool, table, Refuses::Every).await;
            let kept = tables.write(&space, &a, &ending).await;
            let record = tables.parts(&space, &a, None).await;
            let live = texts(
                &place,
                &pool,
                "SELECT run FROM @runs_records JOIN @runs_started USING (space, run) WHERE NOT ended",
            )
            .await;
            refusing(&place, &pool, table, Refuses::None).await;

            assert_eq!(
                (kept, record, live),
                (
                    Err(NotKept::Unavailable),
                    Ok(Some(as_started())),
                    vec!["a".to_owned()]
                ),
                "{table}"
            );
        }

        assert_eq!(tables.write(&space, &a, &ending).await, Ok(()));
    });
}
