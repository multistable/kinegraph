// SPDX-License-Identifier: Apache-2.0
//! A beat and another call for one attempt, made at once through two connections to one database, end as though one came after the other: a beat and a worker's settlement, and a beat and the attempt's hand-out.

use std::num::NonZeroU64;

use at_once::at_once;
use kept_live_runs::{KeptLiveRuns, Limit, Limits};
use kept_runs::KeptRuns;
use kinegraph_runs_sqlite::Tables;

use crate::files::{at, connection, database};
use crate::made::shop;
use crate::racing::raced;
use crate::shared::PATIENT;
use crate::two_of_a_run::said;
use crate::walked::{Walking, begin, kit};

/// Of a beat and a worker's settlement of one attempt at once, the settlement is recorded, and the beat is taken before it or refused as ended.
///
/// Scenario: a run of the suite's own document, `c`, is started and stepped, and its attempt at `again`, of 300 seconds, is handed out to the worker; while a third connection holds the write lock, one adapter takes a beat of it ten seconds in, and another records the worker's settlement of it a second in, on two threads; then the limits that came by an hour in are read.
///
/// Expected behavior:
/// - the settlement is recorded as the run's occurrence numbered 2;
/// - the beat is taken, or refused as ended;
/// - the attempt is among no limits.
#[test]
fn of_a_beat_and_a_settlement_of_one_attempt_at_once_the_settlement_is_recorded() {
    let path = database("beat-and-settlement");
    let kit = kit();
    let (mut c, start) = begin(&kit.both, "c", at(0));
    let tables = Tables::new(connection(&path, PATIENT));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &c.step())).unwrap().unwrap();
    let (hand_out, record) = c.hand_out("again", Some(&kit.worker), at(0)).unwrap();
    at_once(tables.hand_out(&shop(), &hand_out))
        .unwrap()
        .unwrap();
    c.handed_out(record);
    let key = c.attempt("again").unwrap().key.clone();
    let (run, beating, refunded) = (c.run.clone(), key.clone(), kit.refunded.clone());

    let (beaten, settled) = raced(
        &path,
        Tables::new,
        move |own: &Tables| said(at_once(own.beat(&shop(), &beating, at(10)))),
        move |own: &Tables| {
            said(at_once(own.record_settled(
                &shop(),
                &run,
                &key,
                &refunded,
                at(1),
            )))
        },
    );

    let limits = at_once(tables.limits(at(3600))).unwrap().unwrap();
    let ok = said(Some(Ok::<(), ()>(())));
    assert!(beaten == ok || beaten == "Some(Err(Ended))", "{beaten}");
    let two = said(Some(Ok::<NonZeroU64, ()>(NonZeroU64::new(2).unwrap())));
    let again = c.attempt("again").unwrap().key.clone();
    assert_eq!(
        (
            settled,
            limits.passed.iter().any(|limit| limit.key == again)
        ),
        (two, false)
    );
}

/// Of a beat and the hand-out of one attempt at once, the hand-out is kept, and the beat is refused as unknown before it or taken after it.
///
/// Scenario: a run of the suite's own document, `c`, is started and stepped, which opens its attempt at `again`, of 300 seconds; while a third connection holds the write lock, one adapter hands it out to the worker, and another takes a beat of it ten seconds in, on two threads; then the limits that came by 95 seconds in are read.
///
/// Expected behavior:
/// - the hand-out is kept;
/// - the beat is refused as unknown, and the attempt is lost 90 seconds in, among the limits; or it is taken, and the attempt is lost 100 seconds in, not among them.
#[test]
fn of_a_beat_and_a_hand_out_of_one_attempt_at_once_the_beat_is_unknown_or_after_it() {
    let path = database("beat-and-hand-out");
    let kit = kit();
    let (mut c, start) = begin(&kit.both, "c", at(0));
    let tables = Tables::new(connection(&path, PATIENT));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &c.step())).unwrap().unwrap();
    let (hand_out, _) = c.hand_out("again", Some(&kit.worker), at(0)).unwrap();
    let key = c.attempt("again").unwrap().key.clone();
    let beating = key.clone();

    let (handed, beaten) = raced(
        &path,
        Tables::new,
        move |own: &Tables| said(at_once(own.hand_out(&shop(), &hand_out))),
        move |own: &Tables| said(at_once(own.beat(&shop(), &beating, at(10)))),
    );

    let Limits { passed, next: _ } = at_once(tables.limits(at(95))).unwrap().unwrap();
    let lost = (passed.iter())
        .find(|limit| limit.key == key)
        .map(|limit| limit.first);
    let ok = said(Some(Ok::<(), ()>(())));
    let unknown = beaten == "Some(Err(Unknown))";
    assert!(beaten == ok || unknown, "{beaten}");
    assert_eq!(
        (handed, lost.map(|first| (first.limit, first.at))),
        (ok, unknown.then(|| (Limit::Lost, at(90))))
    );
}
