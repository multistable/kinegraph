// SPDX-License-Identifier: Apache-2.0
//! A message and another call for one run, made at once, end as though they came one after the other, whichever of the two is first: another message, a worker's settlement, and the step that ends the run.

use kept_live_runs::{KeptLiveRuns, NotRecorded, Occurrences};
use kept_runs::KeptRuns;
use runs::Occurrence;

use super::at_once::ITS_ROW;
use crate::made::{numbered, shop};
use crate::one_step::in_turn;
use crate::place::{database, run};
use crate::store::store;
use crate::walked::{Walking, at, begin, kit, settled, told};

/// Of two messages for one run at once, both are recorded, numbered in the order in which they came.
///
/// Scenario: the run `a` of two waits is started and stepped, and two messages sent to it, of one id, are recorded at once, the second behind the first.
///
/// Expected behavior:
/// - the one asked first is numbered 2 and the other 3;
/// - the run's occurrences are its `started` and the two, so numbered, each at its own instant.
#[test]
fn of_two_messages_for_one_run_at_once_both_are_numbered_in_turn() {
    let Some(place) = database("two_messages") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let (space, kit, message) = (shop(), kit(), told("m1"));
        let (mut a, start) = begin(&kit.two_waits, "a", at(0));
        tables.start(&space, &start).await.unwrap();
        tables.step(&space, &a.step()).await.unwrap();

        let answers = in_turn(
            &place,
            ITS_ROW,
            tables.record_message(&space, &a.run, &message, at(1)),
            tables.record_message(&space, &a.run, &message, at(2)),
        )
        .await;

        assert_eq!(answers, (Ok(numbered(2)), Ok(numbered(3))));
        for seconds in [1, 2] {
            a.recorded(Occurrence::Message(message.clone()), at(seconds));
        }
        let kept = tables.occurrences(&space, &a.run).await;
        assert_eq!(kept, Ok(a.occurrences()));
    });
}

/// Of a message and a settlement of one run at once, both are recorded, numbered in the order in which they came, whichever is first.
///
/// Scenario: in a schema for each order, the run `a` of the thin workflow is started and stepped, and its attempt handed out; a message sent to it, and the worker's settlement of its attempt, are recorded at once, one behind the other.
///
/// Expected behavior:
/// - the one asked first is numbered 2 and the other 3;
/// - the run's occurrences are its `started` and the two, so numbered.
#[test]
fn of_a_message_and_a_settlement_at_once_both_are_numbered_in_turn() {
    for message_first in [true, false] {
        let Some(place) = database("message_and_settlement") else {
            return;
        };
        run(async {
            let (_, tables) = store(&place).await;
            let (space, kit, message) = (shop(), kit(), told("m1"));
            let (mut a, start) = begin(&kit.thin, "a", at(0));
            tables.start(&space, &start).await.unwrap();
            tables.step(&space, &a.step()).await.unwrap();
            let hand_out = a.handing(&kit.worker, at(0));
            tables.hand_out(&space, &hand_out).await.unwrap();
            let key = a.attempt("refund").unwrap().key.clone();
            let telling = tables.record_message(&space, &a.run, &message, at(1));
            let settling = tables.record_settled(&space, &a.run, &key, &kit.refunded, at(1));

            let numbers = if message_first {
                let (first, second) = in_turn(&place, ITS_ROW, telling, settling).await;
                (first.unwrap(), second.unwrap())
            } else {
                let (first, second) = in_turn(&place, ITS_ROW, settling, telling).await;
                (first.unwrap(), second.unwrap())
            };

            assert_eq!(numbers, (numbered(2), numbered(3)));
            let settlement = kit.refunded.clone();
            let settled = Occurrence::AttemptSettled { key, settlement };
            let mut order = [Occurrence::Message(message), settled];
            if !message_first {
                order.reverse();
            }
            for occurrence in order {
                a.recorded(occurrence, at(1));
            }
            let kept = tables.occurrences(&space, &a.run).await;
            assert_eq!(kept, Ok(a.occurrences()));
        });
    }
}

/// Of a message and the step that ends its run at once, the step is kept, and the message is recorded where it is first and refused as of a run that has ended where it is second; either way the run that ended keeps nothing of it.
///
/// Scenario: in a schema for each order, the run `a` of the thin workflow is walked to its attempt's settlement recorded; the step that takes it and ends the run, and the recording of a message sent to the run, are made at once, one behind the other.
///
/// Expected behavior:
/// - the step is kept;
/// - the message is numbered 3 where it is first, and answered as of a run that has ended where the step is;
/// - the run is not live, and holds no occurrence.
#[test]
fn of_a_message_and_the_step_that_ends_its_run_at_once_nothing_of_it_is_left() {
    for message_first in [true, false] {
        let Some(place) = database("message_and_end") else {
            return;
        };
        run(async {
            let (_, tables) = store(&place).await;
            let (space, kit, message) = (shop(), kit(), told("m1"));
            let mut a = settled(&tables, &kit, "a").await;
            let end = a.step();
            let telling = tables.record_message(&space, &a.run, &message, at(2));
            let ending = tables.step(&space, &end);

            let (stepped, recorded) = if message_first {
                let (recorded, stepped) = in_turn(&place, ITS_ROW, telling, ending).await;
                (stepped, recorded)
            } else {
                in_turn(&place, ITS_ROW, ending, telling).await
            };

            let expected = if message_first {
                Ok(numbered(3))
            } else {
                Err(NotRecorded::Ended)
            };
            assert_eq!((stepped, recorded), (Ok(()), expected));
            let kept = tables.occurrences(&space, &a.run).await;
            assert_eq!(kept, Ok(Occurrences::default()));
            assert_eq!(tables.live().await, Ok(vec![]));
        });
    }
}
