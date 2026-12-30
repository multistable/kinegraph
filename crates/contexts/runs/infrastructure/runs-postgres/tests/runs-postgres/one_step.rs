// SPDX-License-Identifier: Apache-2.0
//! A start finds the run that its key names and keeps as one step, and a write of a record judges and writes as one step: of two made at once, through two connections of one pool, the second judges by what the first left; and one that keeps nothing leaves its connection clean.

use std::future::Future;
use std::num::NonZeroUsize;
use std::sync::Arc;

use kept_runs::{Keep, KeptParts, KeptRuns, NotKept};
use kinegraph_runs_postgres::Tables;
use postgres::Pool;
use runs::record::RecordWrite;

use crate::made::{as_started, key, numbered, orders, part, shop, start, write};
use crate::place::{Place, both, database, process, run};
use crate::store::{placed, run_of, store, texts};
use crate::waiting::{committed, standing, waited_on};

/// Returns how many rows each of runs' tables of the records, the keys and the starts holds, in that order.
async fn counts(place: &Place, pool: &Pool) -> Vec<String> {
    texts(
        place,
        pool,
        "SELECT count(*)::text FROM @runs_records UNION ALL SELECT count(*)::text FROM @runs_keys \
         UNION ALL SELECT count(*)::text FROM @runs_started",
    )
    .await
}

/// Keeps a start of `a` with the key `one` and one of `b` with the key `other`, at once, in the schema of `place`: a transaction of another's holds the table of the keys so that it is read and not written until both wait to write their key; returns what each answers.
async fn started_at_once(
    place: &Place,
    tables: &Tables,
    (one, other): (&str, &str),
) -> (Result<Keep, NotKept>, Result<Keep, NotKept>) {
    let apart = Pool::new(place).unwrap();
    let locked = placed(place, "LOCK TABLE @runs_keys IN SHARE MODE");
    let holder = standing(&apart, &[&locked]).await;
    let (space, a, b) = (shop(), start("a", Some(one)), start("b", Some(other)));
    let (answers, let_go) = both(
        Box::pin(both(
            Box::pin(tables.start(&space, &a)),
            Box::pin(tables.start(&space, &b)),
        )),
        Box::pin(async { committed(waited_on(holder, 2).await, &[]).await }),
    )
    .await;
    assert_eq!(let_go, Ok(()));
    answers
}

/// Two starts kept at once with one key make one run, and the other is answered with it.
///
/// Scenario: two starts of `orders` with the key `order-42` in `shop`, of the runs `a` and `b`, are kept at once, both waiting to write their key before either has.
///
/// Expected behavior:
/// - one is kept, and the other is answered with the run that was kept;
/// - the tables hold one run, one key and one `started`, and the key names the run that was kept.
#[test]
fn of_two_started_at_once_with_one_key_one_is_kept_and_the_other_named() {
    let Some(place) = database("one_key") else {
        return;
    };
    run(async {
        let (pool, tables) = store(&place).await;

        let answers = started_at_once(&place, &tables, ("order-42", "order-42")).await;

        let kept = match &answers {
            (Ok(Keep::Kept), Ok(Keep::Named(named))) if named.0 == "a" => "a",
            (Ok(Keep::Named(named)), Ok(Keep::Kept)) if named.0 == "b" => "b",
            _ => panic!("not one kept and one named: {answers:?}"),
        };
        assert_eq!(counts(&place, &pool).await, ["1", "1", "1"]);
        assert_eq!(
            tables.named(&shop(), &orders(), &key("order-42")).await,
            Ok(Some(run_of(kept)))
        );
    });
}

/// Two starts kept at once with two keys are both kept.
///
/// Scenario: as two starts at once with one key, but with the keys `order-42` and `order-43`.
///
/// Expected behavior:
/// - both are kept, and the tables hold two runs, two keys and two `started`.
#[test]
fn of_two_started_at_once_with_two_keys_both_are_kept() {
    let Some(place) = database("two_keys") else {
        return;
    };
    run(async {
        let (pool, tables) = store(&place).await;

        let answers = started_at_once(&place, &tables, ("order-42", "order-43")).await;

        assert_eq!(answers, (Ok(Keep::Kept), Ok(Keep::Kept)));
        assert_eq!(counts(&place, &pool).await, ["2", "2", "2"]);
    });
}

/// A start whose key another start wrote and did not keep is kept.
///
/// Scenario: a transaction of another's writes the key `order-42` for the run `b` and does not end; a start of `a` with that key is kept, and once it waits on that key, the other is rolled back.
///
/// Expected behavior:
/// - the start of `a` is kept, and the key names `a`.
#[test]
fn a_start_whose_key_another_wrote_and_rolled_back_is_kept() {
    let Some(place) = database("rolled_back") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let apart = Pool::new(&place).unwrap();
        let written = format!(
            "INSERT INTO @runs_keys VALUES ('shop', 'orders', '{}', 'b')",
            runs::hashed("order-42")
        );
        let holder = standing(&apart, &[&placed(&place, &written)]).await;
        let (space, a) = (shop(), start("a", Some("order-42")));

        let (kept, rolled_back) = both(
            Box::pin(tables.start(&space, &a)),
            Box::pin(async { waited_on(holder, 1).await.rollback().await.is_ok() }),
        )
        .await;

        assert_eq!((kept, rolled_back), (Ok(Keep::Kept), true));
        assert_eq!(
            tables.named(&space, &orders(), &key("order-42")).await,
            Ok(Some(run_of("a")))
        );
    });
}

/// Asks `first` and `second` at once, the second behind the first: a transaction of another's holds what `locked` locks, in the schema of `place`, until `first` waits for it, and then `second` behind it; returns what each answers.
pub(crate) async fn in_turn<A, B>(
    place: &Place,
    locked: &str,
    first: impl Future<Output = A>,
    second: impl Future<Output = B>,
) -> (A, B) {
    let apart = Pool::new(place).unwrap();
    let holder = standing(&apart, &[&placed(place, locked)]).await;
    let (one, (other, let_go)) = both(
        Box::pin(first),
        Box::pin(async {
            let holder = waited_on(holder, 1).await;
            both(
                Box::pin(second),
                Box::pin(async { committed(waited_on(holder, 2).await, &[]).await }),
            )
            .await
        }),
    )
    .await;
    assert_eq!(let_go, Ok(()));
    (one, other)
}

/// Keeps the run `a` in the schema of `place`, and makes `first` and `second` of its record at once, the second behind the first at the run's row, as [`in_turn`] has them; returns what each answers, and the record that they leave.
async fn written_at_once(
    place: &Place,
    first: &RecordWrite,
    second: &RecordWrite,
) -> (Result<(), NotKept>, Result<(), NotKept>, KeptParts) {
    let (_, tables) = store(place).await;
    let (space, a) = (shop(), run_of("a"));
    let kept = tables.start(&space, &start("a", None)).await;
    assert_eq!(kept, Ok(Keep::Kept));

    let (one, other) = in_turn(
        place,
        "SELECT FROM @runs_records WHERE run = 'a' FOR UPDATE",
        tables.write(&space, &a, first),
        tables.write(&space, &a, second),
    )
    .await;

    let record = tables.parts(&space, &a, None).await;
    (one, other, record.unwrap().unwrap())
}

/// Of two writes of one run at once, the second judges by the number that the first left, so a write that comes after a later one changes nothing.
///
/// Scenario: the write numbered 3 of the run `a`, which changes the run's own fields and the firing `pay []` at 3, and the write numbered 2, which changes the run's own fields and the token `t` at 2, are made at once, the second behind the first, both begun while the record is numbered 1.
///
/// Expected behavior:
/// - both are answered as made;
/// - the record is numbered 3, with the firing and the run's own fields of the write numbered 3, and without the token.
#[test]
fn two_writes_of_one_run_at_once_end_as_the_ordered_rule_says() {
    let Some(place) = database("two_writes") else {
        return;
    };
    run(async {
        let of_3 = vec![
            part("firings", "pay []", "pay []", 3),
            part("run", "", "", 3),
        ];
        let of_2 = vec![part("run", "", "", 2), part("tokens", "t", "0", 2)];

        let left = written_at_once(&place, &write(3, of_3.clone()), &write(2, of_2)).await;

        let record = KeptParts {
            number: numbered(3),
            parts: of_3,
        };
        assert_eq!(left, (Ok(()), Ok(()), record));
    });
}

/// Of two writes of one run at once, one that comes after the write that ends the run is refused as ended.
///
/// Scenario: the write numbered 2 of the run `a`, which ends it, and the write numbered 3, which changes the token `t`, are made at once, the second behind the first, both begun while the run has not ended.
///
/// Expected behavior:
/// - the first is made, and the second is answered that the run has ended;
/// - the record is numbered 2, without the token.
#[test]
fn a_write_at_once_with_the_one_that_ends_the_run_is_refused_as_ended() {
    let Some(place) = database("ending_at_once") else {
        return;
    };
    run(async {
        let mut ending = write(2, vec![]);
        ending.ends = true;
        let later = write(3, vec![part("tokens", "t", "0", 3)]);

        let left = written_at_once(&place, &ending, &later).await;

        let record = KeptParts {
            number: numbered(2),
            ..as_started()
        };
        assert_eq!(left, (Ok(()), Err(NotKept::Ended), record));
    });
}

/// A start whose key names a run, and a write that keeps nothing, are rolled back and give their connection back to the pool.
///
/// Scenario: the run `a` is kept with a key through a pool of one connection, whose process in the database is read; a start of `b` with that key, a write of `a` numbered 1, and a write of `b`, which is not kept, are asked for, and the process of the pool's connection is read again.
///
/// Expected behavior:
/// - the start is answered with `a`, the write of `a` as made, and that of `b` that no such run is kept;
/// - the pool's connection is served by the same process, so none was closed and made again.
#[test]
fn a_call_that_keeps_nothing_gives_its_connection_back() {
    let Some(mut place) = database("given_back") else {
        return;
    };
    run(async {
        store(&place).await;
        place.connections = NonZeroUsize::MIN;
        let pool = Arc::new(Pool::new(&place).unwrap());
        let tables = Tables::new(Arc::clone(&pool));
        let (space, keyed) = (shop(), Some("order-42"));
        tables.start(&space, &start("a", keyed)).await.unwrap();
        let (connection, before) = process(pool.take().await.unwrap()).await;
        drop(connection);

        let answers = (
            tables.start(&space, &start("b", keyed)).await,
            tables.write(&space, &run_of("a"), &write(1, vec![])).await,
            tables.write(&space, &run_of("b"), &write(2, vec![])).await,
        );

        let (_, after) = process(pool.take().await.unwrap()).await;
        assert_eq!(
            answers,
            (Ok(Keep::Named(run_of("a"))), Ok(()), Err(NotKept::NoRun))
        );
        assert_eq!(after, before);
    });
}
