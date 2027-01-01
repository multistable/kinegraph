// SPDX-License-Identifier: Apache-2.0
//! Two writes of the port for one run made at once end as though they came one after the other: the second judges by what the first left, whichever of the two is first.

use std::num::NonZeroU64;

use kept_live_runs::walking::{Kit, Walk};
use kept_live_runs::{KeptLiveRuns, NotFired, NotHandedOut, NotSettled, NotStepped};
use kept_runs::KeptRuns;
use kinegraph_runs_postgres::Tables;
use runs::Occurrence;

use crate::made::{numbered, shop};
use crate::one_step::in_turn;
use crate::place::{database, run};
use crate::store::store;
use crate::walked::{Walking, at, begin, kit};

/// What locks the row of the run `a`, on which every write of it waits but a beat.
pub(super) const ITS_ROW: &str = "SELECT FROM @runs_records WHERE run = 'a' FOR UPDATE";

/// Keeps the run `a` of the thin workflow in `tables`, started and stepped once, which opens its attempt; returns its walk.
async fn opened<'a>(tables: &Tables, kit: &'a Kit) -> Walk<'a> {
    let (mut a, start) = begin(&kit.thin, "a", at(0));
    tables.start(&shop(), &start).await.unwrap();
    tables.step(&shop(), &a.step()).await.unwrap();
    a
}

/// Keeps the run `a` of two waits in `tables`, started and stepped once, which sets its two timers; returns its walk.
async fn waiting<'a>(tables: &Tables, kit: &'a Kit) -> Walk<'a> {
    let (mut a, start) = begin(&kit.two_waits, "a", at(0));
    tables.start(&shop(), &start).await.unwrap();
    tables.step(&shop(), &a.step()).await.unwrap();
    a
}

/// Of two steps that take one occurrence at once, the first is kept, and the second is refused as not the next.
///
/// Scenario: the run `a` of the thin workflow is started, and its first step is made twice at once, the second behind the first.
///
/// Expected behavior:
/// - the first is kept and the second answered as not the next;
/// - the run has taken one occurrence, and its attempt is ready once.
#[test]
fn of_two_steps_that_take_one_occurrence_at_once_one_is_kept() {
    let Some(place) = database("two_steps") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let (space, kit) = (shop(), kit());
        let (mut a, start) = begin(&kit.thin, "a", at(0));
        tables.start(&space, &start).await.unwrap();
        let step = a.step();

        let answers = in_turn(
            &place,
            ITS_ROW,
            tables.step(&space, &step),
            tables.step(&space, &step),
        )
        .await;

        assert_eq!(answers, (Ok(()), Err(NotStepped::NotNext)));
        assert_eq!(tables.live().await, Ok(vec![a.live()]));
    });
}

/// Of two hand-outs of one attempt at once, the first is kept, and the second is refused as of an attempt that does not wait.
///
/// Scenario: the run `a` of the thin workflow is started and stepped, and its attempt is handed out twice at once, at noon and a second after it, the second behind the first.
///
/// Expected behavior:
/// - the first is kept and the second answered as of an attempt that does not wait;
/// - the attempt is handed out at noon.
#[test]
fn of_two_hand_outs_of_one_attempt_at_once_one_is_kept() {
    let Some(place) = database("two_hand_outs") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let (space, kit) = (shop(), kit());
        let a = opened(&tables, &kit).await;
        let [first, second] =
            [at(0), at(1)].map(|at| a.hand_out("refund", Some(&kit.worker), at).unwrap().0);

        let answers = in_turn(
            &place,
            ITS_ROW,
            tables.hand_out(&space, &first),
            tables.hand_out(&space, &second),
        )
        .await;

        assert_eq!(answers, (Ok(()), Err(NotHandedOut::NotWaiting)));
        let key = &a.attempt("refund").unwrap().key;
        let attempt = tables.attempt(&space, key).await.unwrap().unwrap();
        assert_eq!(attempt.handed_out_at, Some(at(0)));
    });
}

/// Of two settlements of one attempt at once, the first is recorded, and the second is refused as of an attempt that has ended.
///
/// Scenario: the run `a` of the thin workflow is started and stepped, and its attempt handed out; a worker's success of it, at a second past noon, and a worker's failure of it, at two, are recorded at once, the second behind the first.
///
/// Expected behavior:
/// - the first is recorded as the run's occurrence numbered 2, and the second is answered as ended;
/// - the run holds its `started` and the success, and no more.
#[test]
fn of_two_settlements_of_one_attempt_at_once_one_is_recorded() {
    let Some(place) = database("two_settlements") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let (space, kit) = (shop(), kit());
        let mut a = opened(&tables, &kit).await;
        let hand_out = a.handing(&kit.worker, at(0));
        tables.hand_out(&space, &hand_out).await.unwrap();
        let key = a.attempt("refund").unwrap().key.clone();

        let answers = in_turn(
            &place,
            ITS_ROW,
            tables.record_settled(&space, &a.run, &key, &kit.refunded, at(1)),
            tables.record_settled(&space, &a.run, &key, &kit.busy, at(2)),
        )
        .await;

        assert_eq!(answers, (Ok(numbered(2)), Err(NotSettled::Ended)));
        let settlement = kit.refunded.clone();
        a.recorded(Occurrence::AttemptSettled { key, settlement }, at(1));
        let kept = tables.occurrences(&space, &a.run).await;
        assert_eq!(kept, Ok(a.occurrences()));
    });
}

/// Of two firings of one timer at once, the first is recorded, and the second is refused as of a timer that is not set.
///
/// Scenario: the run `a` of two waits is started and stepped, which sets its two timers, and the firing of its first is recorded twice at once, the second behind the first.
///
/// Expected behavior:
/// - the first is recorded as the run's occurrence numbered 2, and the second is answered as of a timer that is not set;
/// - the run's other timer is the one left.
#[test]
fn of_two_firings_of_one_timer_at_once_one_is_recorded() {
    let Some(place) = database("two_firings") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let (space, kit) = (shop(), kit());
        let a = waiting(&tables, &kit).await;
        let early = a.timer("early");

        let answers = in_turn(
            &place,
            ITS_ROW,
            tables.record_fired(&space, &a.run, &early, at(30)),
            tables.record_fired(&space, &a.run, &early, at(31)),
        )
        .await;

        assert_eq!(answers, (Ok(numbered(2)), Err(NotFired::NotSet)));
        let left = tables.timers(at(3600)).await.unwrap().came;
        assert_eq!(left, [a.kept_timer(&a.timer("late")).unwrap()]);
    });
}

/// Of two recordings for one run at once, both are recorded, numbered one after the other.
///
/// Scenario: the run `a` of two waits is started and stepped, which sets its two timers, and the firings of its second and of its first are recorded at once, the second's behind the first's.
///
/// Expected behavior:
/// - the one asked first is numbered 2 and the other 3;
/// - the run holds the three occurrences so numbered, and no timer is left.
#[test]
fn of_two_recordings_for_one_run_at_once_both_are_numbered_in_turn() {
    let Some(place) = database("two_recordings") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let (space, kit) = (shop(), kit());
        let mut a = waiting(&tables, &kit).await;
        let (early, late) = (a.timer("early"), a.timer("late"));

        let answers = in_turn(
            &place,
            ITS_ROW,
            tables.record_fired(&space, &a.run, &late, at(60)),
            tables.record_fired(&space, &a.run, &early, at(61)),
        )
        .await;

        assert_eq!(answers, (Ok(numbered(2)), Ok(numbered(3))));
        a.recorded(Occurrence::TimerFired { key: late }, at(60));
        a.recorded(Occurrence::TimerFired { key: early }, at(61));
        let kept = tables.occurrences(&space, &a.run).await;
        assert_eq!(kept, Ok(a.occurrences()));
        assert_eq!(tables.timers(at(3600)).await.unwrap().came, []);
    });
}

/// Of a step and a hand-out of one run made from one record at once, the first is kept, whichever it is, and the other is refused as made from a record that the store no longer holds.
///
/// Scenario: in a schema for each order, the run `a` of the suite's own document is started and stepped, which opens two attempts and sets a timer, and the timer's firing is recorded; the step that takes the firing, and the hand-out of the attempt at `refund`, both made from the record after the first step, are made at once, one behind the other.
///
/// Expected behavior:
/// - the first is kept, and the other is answered that the store no longer holds the record that it was made from;
/// - the record is numbered one past the one that both were made from; the run has taken the firing exactly where the step was first, and its attempt is handed out exactly where the hand-out was.
#[test]
fn of_a_step_and_a_hand_out_made_from_one_record_at_once_the_first_is_kept() {
    for step_first in [true, false] {
        let Some(place) = database("step_and_hand_out") else {
            return;
        };
        run(async {
            let (_, tables) = store(&place).await;
            let (space, kit) = (shop(), kit());
            let (mut a, start) = begin(&kit.both, "a", at(0));
            tables.start(&space, &start).await.unwrap();
            tables.step(&space, &a.step()).await.unwrap();
            let key = a.timer("pause");
            let fired = tables.record_fired(&space, &a.run, &key, at(30)).await;
            assert_eq!(fired, Ok(numbered(2)));
            a.recorded(Occurrence::TimerFired { key }, at(30));
            let made_from = a.record.number;
            let hand_out = a.hand_out("refund", Some(&kit.worker), at(31)).unwrap().0;
            let step = a.step();
            let (stepping, handing) = (
                tables.step(&space, &step),
                tables.hand_out(&space, &hand_out),
            );

            let answers = if step_first {
                in_turn(&place, ITS_ROW, stepping, handing).await
            } else {
                let (handed, stepped) = in_turn(&place, ITS_ROW, handing, stepping).await;
                (stepped, handed)
            };

            let expected = if step_first {
                (Ok(()), Err(NotHandedOut::OtherRecord))
            } else {
                (Err(NotStepped::OtherRecord), Ok(()))
            };
            assert_eq!(answers, expected);
            let key = &a.attempt("refund").unwrap().key;
            let handed_out_at = (tables.attempt(&space, key).await.unwrap().unwrap()).handed_out_at;
            let record = tables.parts(&space, &a.run, None).await.unwrap().unwrap();
            let taken = tables.live().await.unwrap()[0].taken;
            assert_eq!(
                (
                    record.number.get(),
                    taken.map(NonZeroU64::get),
                    handed_out_at
                ),
                (
                    made_from.get() + 1,
                    Some(if step_first { 2 } else { 1 }),
                    (!step_first).then(|| at(31))
                )
            );
        });
    }
}
