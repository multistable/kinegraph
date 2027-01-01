// SPDX-License-Identifier: Apache-2.0
//! The clause of a run that ended: it keeps its record and its attempts' marks, and nothing that it went on from, and refuses every later call.

use access::Space;
use kept_runs::KeptRuns;

use super::held::{answers, built, read, same};
use super::messages::sent;
use super::{Broken, Clause, fires, live_of, settles, started, stepped, timers_of};
use crate::walking::{AttemptStands, Kit, Walk, unknown_attempt, unknown_timer};
use crate::{
    KeptLiveRuns, NotFired, NotHandedOut, NotRecorded, NotSettled, NotStepped, Occurrences,
};

/// Holds a run of the thin workflow that ended, and every call after its end, to [`Clause::Ended`].
pub(super) async fn ended<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    kit: &Kit,
) -> Result<(), Broken> {
    let clause = Clause::Ended;
    let at = kit.at(11, 0);
    let mut walk = built(Walk::start(&kit.thin, space, "end", at), clause)?;
    started(adapter, &walk, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    let worker = Some(&kit.worker);
    let (hand_out, record) = built(walk.hand_out("refund", worker, at), clause)?;
    answers(adapter.hand_out(space, &hand_out).await, &Ok(()), clause)?;
    walk.handed_out(record);
    settles(
        adapter,
        &mut walk,
        ("refund", &kit.refunded),
        kit.at(11, 1),
        clause,
    )
    .await?;
    let (end, last) = built(walk.next_step(), clause)?;
    answers(adapter.step(space, &end).await, &Ok(()), clause)?;
    walk.stepped(last);
    after_the_end(adapter, &walk, (&end, &hand_out), kit).await?;
    unhanded_ended(adapter, space, kit).await?;
    waits_ended(adapter, space, kit).await
}

/// Holds a run of the thin workflow whose first attempt the engine settled with no hand-out, and which ended once its retry was handed out and settled, to [`Clause::Ended`]: after the end, a worker's settlement of that first attempt is unknown, since it was never handed out.
async fn unhanded_ended<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    kit: &Kit,
) -> Result<(), Broken> {
    let clause = Clause::Ended;
    let walk = Walk::start(&kit.thin, space, "end-unhanded", kit.at(11, 0));
    let mut walk = built(walk, clause)?;
    started(adapter, &walk, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    let first = built(walk.attempt("refund"), clause)?.key.clone();
    let no_worker = ("refund", &kit.no_worker);
    settles(adapter, &mut walk, no_worker, kit.at(11, 1), clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    let ready = built(walk.attempt("refund"), clause)?.not_before;
    let (hand_out, record) = built(walk.hand_out("refund", Some(&kit.worker), ready), clause)?;
    answers(adapter.hand_out(space, &hand_out).await, &Ok(()), clause)?;
    walk.handed_out(record);
    let refunded = ("refund", &kit.refunded);
    settles(adapter, &mut walk, refunded, ready.later_by(SECOND), clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    let late = ready.later_by(SECOND).later_by(SECOND);
    let given = adapter.record_settled(space, &walk.run, &first, &kit.refunded, late);
    answers(given.await, &Err(NotSettled::Unknown), clause)?;
    same(
        &live_of(adapter, &[&walk.run], clause).await?,
        &Vec::new(),
        clause,
    )
}

/// One second.
const SECOND: std::time::Duration = std::time::Duration::from_secs(1);

/// Holds every call of the port after `walk`'s run ended, the step that ended it and a hand-out made before it among them, and a later write of `KeptRuns`, to [`Clause::Ended`].
async fn after_the_end<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    walk: &Walk<'_>,
    (end, hand_out): (&crate::StepWrite, &crate::HandOut),
    kit: &Kit,
) -> Result<(), Broken> {
    let clause = Clause::Ended;
    let (space, run, later) = (&walk.space, &walk.run, kit.at(11, 2));
    answers(
        adapter.step(space, end).await,
        &Err(NotStepped::Ended),
        clause,
    )?;
    let key = built(walk.attempt("refund"), clause)?.key.clone();
    let settled = adapter.record_settled(space, run, &key, &kit.refunded, later);
    answers(settled.await, &Err(NotSettled::Ended), clause)?;
    let never_asked = unknown_attempt();
    let given = adapter.record_settled(space, run, &never_asked, &kit.refunded, later);
    answers(given.await, &Err(NotSettled::Unknown), clause)?;
    let engine_s = adapter.record_settled(space, run, &never_asked, &kit.no_worker, later);
    answers(engine_s.await, &Err(NotSettled::Ended), clause)?;
    let never = unknown_timer();
    let fired = adapter.record_fired(space, run, &never, later);
    answers(fired.await, &Err(NotFired::Ended), clause)?;
    let told = sent("m1");
    let recorded = adapter.record_message(space, run, &told, later);
    answers(recorded.await, &Err(NotRecorded::Ended), clause)?;
    let handed = adapter.hand_out(space, hand_out).await;
    answers(handed, &Err(NotHandedOut::Ended), clause)?;
    same(
        &live_of(adapter, &[run], clause).await?,
        &Vec::new(),
        clause,
    )?;
    let occurrences = read(adapter.occurrences(space, run).await, clause)?;
    same(&occurrences, &Occurrences::default(), clause)?;
    let parts = read(adapter.parts(space, run, None).await, clause)?;
    same(&parts, &Some(walk.parts()), clause)?;
    let past = built(walk.past(), clause)?;
    let written = adapter.write(space, run, &past).await;
    answers(written, &Err(kept_runs::NotKept::Ended), clause)?;
    let kept = read(adapter.attempt(space, &key).await, clause)?;
    let at = kit.at(11, 0);
    same(
        &kept,
        &walk.kept_attempt("refund", Some(at), AttemptStands::RunEnded),
        clause,
    )
}

/// Holds a run of two waits walked to its end, each of its four timers fired and taken, to [`Clause::Ended`]: it is not live, and none of its occurrences and none of its timers is read. No run of this build ends with a timer set or an attempt open, since the machine ends a run only in a step that leaves it neither.
async fn waits_ended<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    kit: &Kit,
) -> Result<(), Broken> {
    let clause = Clause::Ended;
    let walk = Walk::start(&kit.two_waits, space, "end-waits", kit.at(11, 0));
    let mut walk = built(walk, clause)?;
    started(adapter, &walk, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    let fired = [
        ("early", 30),
        ("after_early", 31),
        ("late", 60),
        ("after_late", 61),
    ];
    for (node, seconds) in fired {
        fires(adapter, &mut walk, node, kit.at(11, seconds), clause).await?;
        stepped(adapter, &mut walk, clause).await?;
    }
    let read_all = (
        live_of(adapter, &[&walk.run], clause).await?,
        read(adapter.occurrences(space, &walk.run).await, clause)?,
        timers_of(adapter, &[&walk], kit.at(11, 120), clause)
            .await?
            .came,
    );
    let none = (Vec::new(), Occurrences::default(), Vec::new());
    same(&read_all, &none, clause)
}
