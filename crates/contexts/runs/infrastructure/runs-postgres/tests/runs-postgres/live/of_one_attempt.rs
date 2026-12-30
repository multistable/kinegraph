// SPDX-License-Identifier: Apache-2.0
//! Two calls for one attempt made at once end as though one came after the other, whichever of the two is first: the engine's settlement and a hand-out, and a beat, which waits on the attempt's own row and not on its run's, with a hand-out, a settlement and the end of its run.

use kept_live_runs::walking::{Kit, Walk};
use kept_live_runs::{KeptLiveRuns, Limit, NotBeaten, NotHandedOut};
use kept_runs::KeptRuns;
use kinegraph_runs_postgres::Tables;
use runs::AttemptKey;

use crate::made::{numbered, shop};
use crate::one_step::in_turn;
use crate::place::{database, run};
use crate::store::store;
use crate::walked::{Walking, at, begin, kit};

/// What locks the row of the attempt at `again`, on which a beat of it waits, and each other write of it.
const ITS_ROW: &str = "SELECT FROM @runs_attempts WHERE key LIKE '%again%' FOR UPDATE";

/// Keeps the run `a` of the suite's own document in `tables`, started and stepped once, which opens its attempt at `again`, of 300 seconds; returns its walk, and the attempt's key.
async fn opened<'a>(tables: &Tables, kit: &'a Kit) -> (Walk<'a>, AttemptKey) {
    let (mut a, start) = begin(&kit.both, "a", at(0));
    tables.start(&shop(), &start).await.unwrap();
    tables.step(&shop(), &a.step()).await.unwrap();
    let key = a.attempt("again").unwrap().key.clone();
    (a, key)
}

/// Keeps the run `a` as [`opened`] does, and hands its attempt at `again` out at noon.
async fn held<'a>(tables: &Tables, kit: &'a Kit) -> (Walk<'a>, AttemptKey) {
    let (mut a, key) = opened(tables, kit).await;
    let (hand_out, record) = a.hand_out("again", Some(&kit.worker), at(0)).unwrap();
    tables.hand_out(&shop(), &hand_out).await.unwrap();
    a.handed_out(record);
    (a, key)
}

/// Returns how many seconds past noon the attempt `key`, which a worker holds, is lost, as the limits of the hour after noon say; none where it is not among them.
async fn lost_at(tables: &Tables, key: &AttemptKey) -> Option<u64> {
    let limits = tables.limits(at(3600)).await.unwrap().passed;
    let first = (limits.iter()).find(|limit| limit.key == *key)?.first;
    assert_eq!(first.limit, Limit::Lost);
    (0..=3600).find(|seconds| at(*seconds) == first.at)
}

/// Of the engine's settlement and a hand-out of one attempt at once, the settlement is recorded, and the hand-out is kept only where it came first.
///
/// Scenario: in a schema for each order, the run `a` is stepped, which opens its attempt at `again`; the engine's settlement of it and its hand-out are made at once, one behind the other at the run's row.
///
/// Expected behavior:
/// - the settlement is recorded as the run's occurrence numbered 2 in either order;
/// - the hand-out behind it is refused as of an attempt that does not wait, and the one before it is kept; the attempt has ended, and is handed out exactly where the hand-out was kept.
#[test]
fn of_a_settlement_and_a_hand_out_of_one_attempt_at_once_the_settlement_is_recorded() {
    let its_run = "SELECT FROM @runs_records WHERE run = 'a' FOR UPDATE";
    for settled_first in [true, false] {
        let Some(place) = database("settled_and_handed") else {
            return;
        };
        run(async {
            let (_, tables) = store(&place).await;
            let (space, kit) = (shop(), kit());
            let (a, key) = opened(&tables, &kit).await;
            let hand_out = a.hand_out("again", Some(&kit.worker), at(0)).unwrap().0;
            let settling = tables.record_settled(&space, &a.run, &key, &kit.no_worker, at(1));
            let handing = tables.hand_out(&space, &hand_out);

            let answers = if settled_first {
                in_turn(&place, its_run, settling, handing).await
            } else {
                let (handed, settled) = in_turn(&place, its_run, handing, settling).await;
                (settled, handed)
            };

            let handed = if settled_first {
                Err(NotHandedOut::NotWaiting)
            } else {
                Ok(())
            };
            assert_eq!(answers, (Ok(numbered(2)), handed));
            let attempt = tables.attempt(&space, &key).await.unwrap().unwrap();
            assert_eq!(
                (attempt.ended, attempt.handed_out_at),
                (true, (!settled_first).then(|| at(0)))
            );
        });
    }
}

/// Of a beat and the hand-out of one attempt at once, the hand-out is kept, and the beat is kept after it, or refused before it as of an attempt that no one holds.
///
/// Scenario: in a schema for each order, the run `a` is stepped, which opens its attempt at `again`; its hand-out at noon and a beat of it ten seconds in are made at once, one behind the other at the attempt's row; then the limits of the hour after noon are read.
///
/// Expected behavior:
/// - the hand-out is kept in either order;
/// - the beat behind it is kept, and the attempt is lost 100 seconds in; the beat before it is refused as unknown, and the attempt is lost 90 seconds in.
#[test]
fn of_a_beat_and_a_hand_out_of_one_attempt_at_once_the_beat_is_unknown_or_after_it() {
    for handed_first in [true, false] {
        let Some(place) = database("beat_and_handed") else {
            return;
        };
        run(async {
            let (_, tables) = store(&place).await;
            let (space, kit) = (shop(), kit());
            let (a, key) = opened(&tables, &kit).await;
            let hand_out = a.hand_out("again", Some(&kit.worker), at(0)).unwrap().0;
            let handing = tables.hand_out(&space, &hand_out);
            let beating = tables.beat(&space, &key, at(10));

            let answers = if handed_first {
                in_turn(&place, ITS_ROW, handing, beating).await
            } else {
                let (beaten, handed) = in_turn(&place, ITS_ROW, beating, handing).await;
                (handed, beaten)
            };

            let (beaten, lost) = if handed_first {
                (Ok(()), 100)
            } else {
                (Err(NotBeaten::Unknown), 90)
            };
            assert_eq!(answers, (Ok(()), beaten));
            assert_eq!(lost_at(&tables, &key).await, Some(lost));
        });
    }
}

/// Of a beat and a worker's settlement of one attempt at once, the settlement is recorded, and the beat is kept before it, or refused after it as of an attempt that has ended.
///
/// Scenario: in a schema for each order, the run `a`'s attempt at `again` is handed out to a worker at noon; a beat of it ten seconds in and the worker's settlement of it are made at once, one behind the other at the attempt's row; then the limits of the hour after noon are read.
///
/// Expected behavior:
/// - the settlement is recorded as the run's occurrence numbered 2 in either order;
/// - the beat before it is kept, and the one behind it is refused as ended;
/// - the attempt is among no limits.
#[test]
fn of_a_beat_and_a_settlement_of_one_attempt_at_once_the_settlement_is_recorded() {
    for settled_first in [true, false] {
        let Some(place) = database("beat_and_settled") else {
            return;
        };
        run(async {
            let (_, tables) = store(&place).await;
            let (space, kit) = (shop(), kit());
            let (a, key) = held(&tables, &kit).await;
            let settling = tables.record_settled(&space, &a.run, &key, &kit.refunded, at(11));
            let beating = tables.beat(&space, &key, at(10));

            let answers = if settled_first {
                in_turn(&place, ITS_ROW, settling, beating).await
            } else {
                let (beaten, settled) = in_turn(&place, ITS_ROW, beating, settling).await;
                (settled, beaten)
            };

            let beaten = if settled_first {
                Err(NotBeaten::Ended)
            } else {
                Ok(())
            };
            assert_eq!(answers, (Ok(numbered(2)), beaten));
            assert_eq!(lost_at(&tables, &key).await, None);
        });
    }
}

/// Of a beat and the end of its attempt's run at once, the run ends, and the beat is kept before it, or refused after it as ended.
///
/// Scenario: in a schema for each order, the run `a`'s attempt at `again` is handed out to a worker at noon; a beat of it ten seconds in and a write of the port that keeps the runs which ends the run, and leaves the attempt's marks as they are, are made at once, one behind the other at the attempt's row.
///
/// Expected behavior:
/// - the write is made in either order;
/// - the beat before it is kept, and the one behind it is refused as ended.
#[test]
fn of_a_beat_and_the_end_of_its_run_at_once_the_beat_is_ended_or_before_it() {
    for ended_first in [true, false] {
        let Some(place) = database("beat_and_ended") else {
            return;
        };
        run(async {
            let (_, tables) = store(&place).await;
            let (space, kit) = (shop(), kit());
            let (a, key) = held(&tables, &kit).await;
            let end = a.ending();
            let ending = tables.write(&space, &a.run, &end);
            let beating = tables.beat(&space, &key, at(10));

            let answers = if ended_first {
                in_turn(&place, ITS_ROW, ending, beating).await
            } else {
                let (beaten, ended) = in_turn(&place, ITS_ROW, beating, ending).await;
                (ended, beaten)
            };

            let beaten = if ended_first {
                Err(NotBeaten::Ended)
            } else {
                Ok(())
            };
            assert_eq!(answers, (Ok(()), beaten));
            let attempt = tables.attempt(&space, &key).await.unwrap().unwrap();
            assert_eq!((attempt.ended, attempt.attempt), (false, None));
        });
    }
}
