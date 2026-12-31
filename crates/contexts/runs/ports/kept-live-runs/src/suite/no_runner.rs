// SPDX-License-Identifier: Apache-2.0
//! The clause of an attempt at the work of a mounted process: the step that asks for it settles it, each of two under a number of its own, and keeps nothing of it.

use access::Space;
use graphs::KindAndVersion;
use kept_runs::KeptRuns;
use runs::MaxJobs;

use super::held::{answers, built, read, same};
use super::limits::limits_of;
use super::ready::of_runs;
use super::{Broken, Clause, fires, holds, settles, started, stepped};
use crate::walking::{Kit, Walk};
use crate::{KeptLiveRuns, NotBeaten, NotHandedOut, NotSettled, NotStepped};

/// Holds the step that asks for the work of a mounted process to [`Clause::NoRunner`], over one run of the suite's own document that has two after a wait.
///
/// The run is started and stepped, its refund handed out, the wait's timer fired 30 seconds in and the refund settled a second later: two occurrences recorded and not taken. The step that takes the first asks for the mounted work of `pack` and of `label`: made from the record above the store's, it is refused, and the run stands as it stood; made from the store's, it is kept, and the run's occurrences and its record are those of the walk, which notes what the step records as its fourth and its fifth. An hour later, when any attempt of the kind would be ready and past each of its limits, the ready read of that kind gives none of the run's, and so does the limits' read; the key of the attempt at `pack` finds nothing, and that attempt is handed out to no worker, beaten by none and settled by none. Three more steps take the refund's settlement and those of the two attempts.
pub(super) async fn no_runner<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    kit: &Kit,
) -> Result<(), Broken> {
    let clause = Clause::NoRunner;
    let at = |seconds| kit.at(16, seconds);
    let mut walk = built(Walk::start(&kit.packing, space, "no-runner", at(0)), clause)?;
    started(adapter, &walk, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    let worker = Some(&kit.worker);
    let (hand_out, record) = built(walk.hand_out("refund", worker, at(0)), clause)?;
    answers(adapter.hand_out(space, &hand_out).await, &Ok(()), clause)?;
    walk.handed_out(record);
    fires(adapter, &mut walk, "pause", at(30), clause).await?;
    settles(
        adapter,
        &mut walk,
        ("refund", &kit.refunded),
        at(31),
        clause,
    )
    .await?;
    let above = built(walk.raised_step(), clause)?;
    answers(
        adapter.step(space, &above).await,
        &Err(NotStepped::OtherRecord),
        clause,
    )?;
    holds(adapter, &walk, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    holds(adapter, &walk, clause).await?;

    let later = at(3_600);
    let kinds = [built(KindAndVersion::written("shop.pack@1"), clause)?];
    let ready = adapter.ready_attempts(space, &kinds, later, MaxJobs::MOST, &[]);
    let ready = of_runs(&read(ready.await, clause)?, &[&walk.run]);
    let key = built(walk.attempt("pack"), clause)?.key.clone();
    let kept = read(adapter.attempt(space, &key).await, clause)?;
    let limits = limits_of(adapter, &[&walk], later, clause).await?;
    same(
        &(ready, kept, limits.passed),
        &(Vec::new(), None, Vec::new()),
        clause,
    )?;
    let (hand_out, _) = built(walk.hand_out("pack", worker, later), clause)?;
    answers(
        adapter.hand_out(space, &hand_out).await,
        &Err(NotHandedOut::NotWaiting),
        clause,
    )?;
    answers(
        adapter.beat(space, &key, later).await,
        &Err(NotBeaten::Unknown),
        clause,
    )?;
    let settled = adapter.record_settled(space, &walk.run, &key, &kit.refunded, later);
    answers(settled.await, &Err(NotSettled::Unknown), clause)?;
    holds(adapter, &walk, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    stepped(adapter, &mut walk, clause).await
}
