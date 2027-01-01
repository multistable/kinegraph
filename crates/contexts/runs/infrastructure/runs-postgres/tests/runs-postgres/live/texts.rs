// SPDX-License-Identifier: Apache-2.0
//! A run's id, an attempt's key, a timer's key and a kind that hold U+0000, which no row can hold, are each one that the store does not keep, and each call answers so.

use kept_live_runs::{
    KeptLiveRuns, NotBeaten, NotFired, NotHandedOut, NotRecorded, NotSettled, NotStepped,
    Occurrences,
};
use runs::{AttemptKey, MaxJobs, TimerKey};

use super::kept;
use crate::made::shop;
use crate::place::{database, run};
use crate::store::{run_of, store, unreached};
use crate::walked::{Walking, at, begin, kit, told};

/// A call that names a run whose id holds U+0000 answers what it answers for a run that is not kept, and asks the database nothing.
///
/// Scenario: a run of the suite's own document whose id is `a`, U+0000 and `b` is walked past its first step, and nothing of it is kept; its occurrences, that step, a settlement of its attempt, the firing of its timer, a message sent to it and the hand-out of its attempt are asked of an adapter whose pool's port no program listens on.
///
/// Expected behavior:
/// - it holds no occurrence;
/// - the step is answered as not the next, the settlement as unknown, the firing as of a timer that is not set, the message as of a run that is not kept, and the hand-out as of an attempt that does not wait.
#[test]
fn a_live_call_of_a_run_whose_id_holds_u_0000_does_not_ask_the_database() {
    let Some(place) = database("live_run_nul") else {
        return;
    };
    let tables = unreached(place);
    run(async {
        let (space, kit) = (shop(), kit());
        let (mut walk, _) = begin(&kit.both, "a\0b", at(0));
        let step = walk.step();
        let hand_out = walk.handing(&kit.worker, at(0));
        let (of, key) = (&walk.run, &walk.attempt("refund").unwrap().key);
        let timer = walk.timer("pause");

        assert_eq!(
            tables.occurrences(&space, of).await,
            Ok(Occurrences::default())
        );
        assert_eq!(tables.step(&space, &step).await, Err(NotStepped::NotNext));
        assert_eq!(
            (tables.record_settled(&space, of, key, &kit.refunded, at(1))).await,
            Err(NotSettled::Unknown)
        );
        assert_eq!(
            tables.record_fired(&space, of, &timer, at(30)).await,
            Err(NotFired::NotSet)
        );
        assert_eq!(
            (tables.record_message(&space, of, &told("m1"), at(1))).await,
            Err(NotRecorded::NotKept)
        );
        assert_eq!(
            tables.hand_out(&space, &hand_out).await,
            Err(NotHandedOut::NotWaiting)
        );
    });
}

/// An attempt's key and a timer's key that hold U+0000 are ones that the store does not keep, and a call that names a run beside one still answers first whether the run has ended.
///
/// Scenario: in a schema as `kept` leaves it, `e` is ended by its step. An attempt whose key is `a`, U+0000 and `b` is asked for, and a beat of it; a worker's settlement and the engine's of such an attempt, and the firing of a timer of such a key, are recorded for `a`, which is live, for `e`, which has ended, and for `z`, which is not kept.
///
/// Expected behavior:
/// - the store holds no such attempt, and the beat is answered as unknown;
/// - a worker's settlement is answered as unknown of each run, since none was handed out;
/// - the engine's settlement is answered as unknown, and the firing as of a timer that is not set, of `a` and of `z`; and both as ended of `e`.
#[test]
fn a_key_that_holds_u_0000_is_one_that_is_not_kept() {
    let Some(place) = database("live_key_nul") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let (space, kit) = (shop(), kit());
        let asks = kept(&tables, &kit).await;
        tables.step(&space, &asks.ending).await.unwrap();
        let (key, timer) = (AttemptKey("a\0b".to_owned()), TimerKey("a\0b".to_owned()));

        assert_eq!(tables.attempt(&space, &key).await, Ok(None));
        assert_eq!(
            tables.beat(&space, &key, at(1)).await,
            Err(NotBeaten::Unknown)
        );
        for (of, settled, fired) in [
            ("a", NotSettled::Unknown, NotFired::NotSet),
            ("e", NotSettled::Ended, NotFired::Ended),
            ("z", NotSettled::Unknown, NotFired::NotSet),
        ] {
            let run = run_of(of);
            let by_worker = tables.record_settled(&space, &run, &key, &kit.refunded, at(3));
            assert_eq!(by_worker.await, Err(NotSettled::Unknown), "{of}");
            let by_engine = tables.record_settled(&space, &run, &key, &kit.no_worker, at(3));
            assert_eq!(by_engine.await, Err(settled), "{of}");
            let firing = tables.record_fired(&space, &run, &timer, at(3));
            assert_eq!(firing.await, Err(fired), "{of}");
        }
    });
}

/// The ready attempts are given though a kind that a worker takes, or a run that is left out, holds U+0000: no attempt is of such a kind or of such a run.
///
/// Scenario: in a schema as `kept` leaves it, the attempts ready at noon are asked for of the kind of every attempt and of one that holds U+0000, leaving out a run whose id holds it; then of the second kind alone; then of both, leaving out `a` too.
///
/// Expected behavior:
/// - the first gives `a`'s attempt at `again` and `c`'s at `refund`;
/// - the second gives none, and the third `c`'s alone.
#[test]
fn a_kind_and_a_run_left_out_that_hold_u_0000_leave_the_ready_attempts_as_they_are() {
    let Some(place) = database("live_kind_nul") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let space = shop();
        let asks = kept(&tables, &kit()).await;
        let nul = graphs::KindAndVersion("shop\0pay@1".to_owned());
        let both = [nul.clone(), asks.kinds[0].clone()];
        let mut found = Vec::new();
        for (kinds, leaving_out) in [
            (&both[..], vec![run_of("a\0b")]),
            (&[nul], vec![]),
            (&both[..], vec![run_of("a\0b"), run_of("a")]),
        ] {
            let ready = tables.ready_attempts(&space, kinds, at(0), MaxJobs::MOST, &leaving_out);
            let attempts = ready.await.unwrap().attempts.into_iter();
            found.push(attempts.map(|ready| ready.run.0).collect::<Vec<_>>());
        }

        assert_eq!(found, [vec!["a", "c"], vec![], vec!["c"]]);
    });
}
