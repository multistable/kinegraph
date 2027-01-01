// SPDX-License-Identifier: Apache-2.0
//! The local runner's own port over Postgres, beyond its suite: each write kept all or none, two calls made at once, the one state of each read, a run's end by a step, what is not as it was written, no database to reach, and the texts that no row can hold.

mod all_or_none;
mod asking;
mod at_once;
mod ended;
mod gate;
mod messages;
mod of_one_attempt;
mod one_state;
mod texts;
mod unavailable;
mod unreadable;

use graphs::KindAndVersion;
use kept_live_runs::walking::Kit;
use kept_live_runs::{HandOut, KeptLiveRuns, StepWrite};
use kept_runs::KeptRuns;
use kinegraph_runs_postgres::Tables;
use runs::{AttemptKey, MaxJobs, Occurrence, RunId, Settled, TimerKey};

use crate::answer::Answer;
use crate::answers::answered;
use crate::made::shop;
use crate::walked::{Walking, at, begin, settled, told};

/// A write of the port, as [`Asks::made`] makes it.
#[derive(Clone, Copy, Debug)]
enum Write {
    /// The first step of `d`, which opens two attempts and sets a timer.
    Step,
    /// The step of `e` that takes its attempt's settlement and ends the run.
    Ending,
    /// The hand-out of `a`'s attempt at `again`.
    HandOut,
    /// The recording of the engine's settlement of that attempt.
    Settlement,
    /// The recording of the firing of `b`'s first timer.
    Firing,
    /// The recording of a message sent to `a`.
    Message,
    /// A beat of `c`'s attempt at `again`.
    Beat,
}

/// Every write of the port.
const WRITES: [Write; 7] = [
    Write::Step,
    Write::Ending,
    Write::HandOut,
    Write::Settlement,
    Write::Firing,
    Write::Message,
    Write::Beat,
];

/// What the tests ask of the store that [`kept`] leaves: seven writes, each of which it keeps, and what the reads name.
struct Asks {
    /// The first step of `d`.
    step: StepWrite,
    /// The step that ends `e`.
    ending: StepWrite,
    /// The run of the suite's own document whose attempt at `refund` was handed out and settled, which it has not taken.
    a: RunId,
    /// `a`'s attempt at `again`, which waits.
    again: AttemptKey,
    /// The hand-out of it.
    hand_out: HandOut,
    /// The engine's settlement of it.
    settlement: Settled,
    /// The run of two waits, both set.
    b: RunId,
    /// `b`'s first timer, thirty seconds past noon.
    timer: TimerKey,
    /// `c`'s attempt at `again`, which a worker holds.
    held: AttemptKey,
    /// The kind of every attempt.
    kinds: [KindAndVersion; 1],
}

/// Keeps in `tables` five runs in `shop`, each started at noon, and returns what the tests ask of them: `a`, of the suite's own document, stepped once, which opens two attempts and sets a timer, with its attempt at `refund` handed out and settled; `b`, of two waits, stepped once, which sets its two timers; `c`, of the suite's own document, stepped once and its attempt at `again` handed out to a worker; `d`, of the suite's own document, started; and `e`, of the thin workflow, stepped once and its attempt handed out and settled.
async fn kept(tables: &Tables, kit: &Kit) -> Asks {
    let space = shop();
    let (mut a, start) = begin(&kit.both, "a", at(0));
    tables.start(&space, &start).await.unwrap();
    tables.step(&space, &a.step()).await.unwrap();
    let hand_out = a.handing(&kit.worker, at(0));
    tables.hand_out(&space, &hand_out).await.unwrap();
    let (key, settlement) = (
        a.attempt("refund").unwrap().key.clone(),
        kit.refunded.clone(),
    );
    (tables.record_settled(&space, &a.run, &key, &settlement, at(1)))
        .await
        .unwrap();
    a.recorded(Occurrence::AttemptSettled { key, settlement }, at(1));
    let (mut b, start) = begin(&kit.two_waits, "b", at(0));
    tables.start(&space, &start).await.unwrap();
    tables.step(&space, &b.step()).await.unwrap();
    let (mut c, start) = begin(&kit.both, "c", at(0));
    tables.start(&space, &start).await.unwrap();
    tables.step(&space, &c.step()).await.unwrap();
    let hand_out = c.hand_out("again", Some(&kit.worker), at(0)).unwrap().0;
    tables.hand_out(&space, &hand_out).await.unwrap();
    let (mut fresh, start) = begin(&kit.both, "d", at(0));
    tables.start(&space, &start).await.unwrap();
    let mut last = settled(tables, kit, "e").await;
    let again = a.attempt("again").unwrap();
    Asks {
        step: fresh.step(),
        ending: last.step(),
        again: again.key.clone(),
        hand_out: a.hand_out("again", None, at(2)).unwrap().0,
        settlement: kit.no_worker.clone(),
        kinds: [KindAndVersion::of(&again.kind, &again.version)],
        a: a.run.clone(),
        timer: b.timer("early"),
        held: c.attempt("again").unwrap().key.clone(),
        b: b.run,
    }
}

impl Asks {
    /// Returns how `tables` answers `write`.
    async fn made(&self, tables: &Tables, write: Write) -> Answer {
        let space = shop();
        match write {
            Write::Step => answered(tables.step(&space, &self.step).await),
            Write::Ending => answered(tables.step(&space, &self.ending).await),
            Write::HandOut => answered(tables.hand_out(&space, &self.hand_out).await),
            Write::Settlement => {
                let (run, key, settlement) = (&self.a, &self.again, &self.settlement);
                answered((tables.record_settled(&space, run, key, settlement, at(3))).await)
            }
            Write::Firing => {
                answered((tables.record_fired(&space, &self.b, &self.timer, at(30))).await)
            }
            Write::Message => {
                let message = told("m1");
                answered((tables.record_message(&space, &self.a, &message, at(3))).await)
            }
            Write::Beat => answered(tables.beat(&space, &self.held, at(1)).await),
        }
    }

    /// Returns how `tables` answers each of [`WRITES`], in their order.
    async fn writes(&self, tables: &Tables) -> [Answer; 7] {
        let [step, ending, hand_out, settlement, firing, message, beat] = WRITES;
        [
            self.made(tables, step).await,
            self.made(tables, ending).await,
            self.made(tables, hand_out).await,
            self.made(tables, settlement).await,
            self.made(tables, firing).await,
            self.made(tables, message).await,
            self.made(tables, beat).await,
        ]
    }

    /// Returns how `tables` answers each read of the port, in their order: the live runs, `a`'s occurrences, the timers of the hour after noon, the attempts ready at noon, `a`'s attempt at `again`, and the limits of the hour after noon.
    async fn reads(&self, tables: &Tables) -> [Answer; 6] {
        let space = shop();
        let ready = tables.ready_attempts(&space, &self.kinds, at(0), MaxJobs::MOST, &[]);
        [
            answered(tables.live().await),
            answered(tables.occurrences(&space, &self.a).await),
            answered(tables.timers(at(3600)).await),
            answered(ready.await),
            answered(tables.attempt(&space, &self.again).await),
            answered(tables.limits(at(3600)).await),
        ]
    }
}
