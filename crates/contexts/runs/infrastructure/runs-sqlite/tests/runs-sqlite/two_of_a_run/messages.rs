// SPDX-License-Identifier: Apache-2.0
//! A message and another call for one run, made at once through two connections to one database, end as though one came after the other: another message, a worker's settlement, and the step that ends the run.

use at_once::at_once;
use kept_live_runs::{KeptLiveRuns, Occurrences};
use kept_runs::KeptRuns;
use kinegraph_runs_sqlite::Tables;
use runs::Occurrence;

use super::said;
use crate::files::{connection, database};
use crate::made::{numbered, shop};
use crate::racing::raced;
use crate::shared::PATIENT;
use crate::walked::{Walking, at, begin, kit, settled, told};

/// Of two messages for one run at once, both are recorded, numbered one after the other.
///
/// Scenario: a run of two waits, `b`, is started and stepped; while a third connection holds the write lock, two adapters each record a message sent to it, `m1` and `m2`, on two threads.
///
/// Expected behavior:
/// - the two are numbered 2 and 3, in either order;
/// - the run's occurrences are its `started` and the two messages, each whole under the number that its call was answered.
#[test]
fn of_two_messages_for_one_run_at_once_both_are_numbered_in_turn() {
    let path = database("two-messages");
    let kit = kit();
    let (mut b, start) = begin(&kit.two_waits, "b", at(0));
    let tables = Tables::new(connection(&path, PATIENT));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &b.step())).unwrap().unwrap();
    let telling = |id: &str| {
        let (run, message) = (b.run.clone(), told(id));
        move |own: &Tables| at_once(own.record_message(&shop(), &run, &message, at(1)))
    };

    let (one, other) = raced(&path, Tables::new, telling("m1"), telling("m2"));

    let numbers = [one, other].map(|answer| answer.unwrap().unwrap());
    let order = if numbers[0] < numbers[1] {
        ["m1", "m2"]
    } else {
        ["m2", "m1"]
    };
    for id in order {
        b.recorded(Occurrence::Message(told(id)), at(1));
    }
    let kept = at_once(tables.occurrences(&shop(), &b.run)).unwrap();
    assert_eq!(kept, Ok(b.occurrences()));
    assert_eq!(numbers.iter().min(), Some(&numbered(2)));
    assert_eq!(numbers.iter().max(), Some(&numbered(3)));
}

/// Of a message and a settlement of one run at once, both are recorded, numbered one after the other.
///
/// Scenario: a run of the thin workflow, `a`, is started and stepped, and its attempt handed out; while a third connection holds the write lock, one adapter records a message sent to it, and another the worker's settlement of its attempt, on two threads.
///
/// Expected behavior:
/// - one is numbered 2 and the other 3;
/// - the run's occurrences are its `started` and the two, each under the number that its call was answered.
#[test]
fn of_a_message_and_a_settlement_at_once_both_are_numbered_in_turn() {
    let path = database("message-and-settlement");
    let kit = kit();
    let (mut a, start) = begin(&kit.thin, "a", at(0));
    let tables = Tables::new(connection(&path, PATIENT));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &a.step())).unwrap().unwrap();
    at_once(tables.hand_out(&shop(), &a.handing(&kit.worker, at(0))))
        .unwrap()
        .unwrap();
    let key = a.attempt("refund").unwrap().key.clone();
    let (to, run) = (a.run.clone(), a.run.clone());
    let (settling, refunded) = (key.clone(), kit.refunded.clone());

    let (message_s, settlement_s) = raced(
        &path,
        Tables::new,
        move |own: &Tables| {
            said(at_once(own.record_message(
                &shop(),
                &to,
                &told("m1"),
                at(1),
            )))
        },
        move |own: &Tables| {
            said(at_once(own.record_settled(
                &shop(),
                &run,
                &settling,
                &refunded,
                at(1),
            )))
        },
    );

    let [second, third] = [2, 3].map(|number| said(Some(Ok::<_, ()>(numbered(number)))));
    let message = Occurrence::Message(told("m1"));
    let settlement = kit.refunded.clone();
    let settled = Occurrence::AttemptSettled { key, settlement };
    let (order, expected) = if message_s == second {
        ([message, settled], (second, third))
    } else {
        ([settled, message], (third, second))
    };
    for occurrence in order {
        a.recorded(occurrence, at(1));
    }
    assert_eq!((message_s, settlement_s), expected);
    let kept = at_once(tables.occurrences(&shop(), &a.run)).unwrap();
    assert_eq!(kept, Ok(a.occurrences()));
}

/// Of a message and the step that ends its run at once, the step is kept, and the message is recorded before it or refused as of a run that has ended; either way the run that ended keeps nothing of it.
///
/// Scenario: a run of the thin workflow, `a`, is walked to its attempt's settlement recorded; while a third connection holds the write lock, one adapter makes the step that takes it and ends the run, and another records a message sent to the run, on two threads.
///
/// Expected behavior:
/// - the step is kept;
/// - the message is answered as numbered 3, or as of a run that has ended;
/// - the run is not live, and holds no occurrence.
#[test]
fn of_a_message_and_the_step_that_ends_its_run_at_once_nothing_of_it_is_left() {
    let path = database("message-and-end");
    let kit = kit();
    let tables = Tables::new(connection(&path, PATIENT));
    let mut a = at_once(settled(&tables, &kit, "a")).unwrap();
    let (end, to) = (a.step(), a.run.clone());

    let (stepped, recorded) = raced(
        &path,
        Tables::new,
        move |own: &Tables| said(at_once(own.step(&shop(), &end))),
        move |own: &Tables| {
            said(at_once(own.record_message(
                &shop(),
                &to,
                &told("m1"),
                at(2),
            )))
        },
    );

    assert_eq!(stepped, said(Some(Ok::<(), ()>(()))));
    let third = said(Some(Ok::<_, ()>(numbered(3))));
    assert!(
        recorded == third || recorded == "Some(Err(Ended))",
        "{recorded}"
    );
    let kept = at_once(tables.occurrences(&shop(), &a.run)).unwrap();
    assert_eq!(kept, Ok(Occurrences::default()));
    assert_eq!(at_once(tables.live()), Some(Ok(vec![])));
}
