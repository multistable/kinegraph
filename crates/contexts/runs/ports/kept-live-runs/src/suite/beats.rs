// SPDX-License-Identifier: Apache-2.0
//! The clause of a beat: it moves the 90 seconds of an attempt that a worker holds, counted from the latest beat, and nothing else, and is refused for an attempt that the space does not keep, that was never handed out, or that has ended at the beat's instant.

use access::Space;
use kept_runs::KeptRuns;
use runs::{AttemptKey, Instant};

use super::held::{answers, built, same};
use super::limits::{ended_by_a_write, in_order, limits_of};
use super::{Broken, Clause, settles, started, stepped};
use crate::walking::{Kit, Walk, unknown_attempt};
use crate::{KeptLiveRuns, Limit, Limits, NotBeaten};

/// Holds beats to [`Clause::Beat`], over four runs of the suite's own document, two of them of one id in the two spaces, and two of the thin workflow.
///
/// The first run of the suite's document is stepped, and a beat is asked of an attempt that no step asked for, of its `refund` in the other space, which keeps none, and of its `refund` while it waits. Both its attempts are then handed out to the worker: `refund`, of 60 seconds, passes its deadline first, and `again`, of 300, its 90 seconds; a beat is asked of `again` in the other space. `again` is beaten 60 seconds in and then 30 seconds in, so it is lost 150 seconds in, 90 seconds after the latest beat; then `refund` is beaten at its deadline, and `again` as it is lost. The second run's `again` is handed out to no worker, so it passes its deadline alone, 300 seconds in; it is beaten 10 seconds in, settled by the worker 20 seconds in, and beaten 30 seconds in; its `refund`, which waited, is then ended by the engine 300 seconds in and beaten a second later. One thin run's attempt is handed out and a write ends its run, and a beat is asked of it; the other thin run is ended by a write with its attempt waiting, and a beat is asked of that. Of the two runs of one id, `again` is handed out to the worker in each, and beaten 60 seconds in, in the first space alone.
pub(super) async fn beat<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    other: &Space,
    kit: &Kit,
) -> Result<(), Broken> {
    let clause = Clause::Beat;
    let at = |seconds| kit.at(15, seconds);
    let mut held = built(Walk::start(&kit.both, space, "beat", at(0)), clause)?;
    started(adapter, &held, clause).await?;
    stepped(adapter, &mut held, clause).await?;
    let refund = built(held.attempt("refund"), clause)?.key.clone();
    let again = built(held.attempt("again"), clause)?.key.clone();
    for (of, key) in [
        (space, &unknown_attempt()),
        (other, &refund),
        (space, &refund),
    ] {
        beats(adapter, (of, key, at(0)), Err(NotBeaten::Unknown), clause).await?;
    }
    let worker = Some(&kit.worker);
    for node in ["refund", "again"] {
        let (hand_out, record) = built(held.hand_out(node, worker, at(0)), clause)?;
        answers(adapter.hand_out(space, &hand_out).await, &Ok(()), clause)?;
        held.handed_out(record);
    }
    beats(
        adapter,
        (other, &again, at(50)),
        Err(NotBeaten::Unknown),
        clause,
    )
    .await?;
    beats(adapter, (space, &again, at(60)), Ok(()), clause).await?;
    beats(adapter, (space, &again, at(30)), Ok(()), clause).await?;
    let before = Limits {
        passed: vec![built(
            held.kept_limit("refund", Limit::Deadline, at(60)),
            clause,
        )?],
        next: Some(at(150)),
    };
    same(
        &limits_of(adapter, &[&held], at(149), clause).await?,
        &before,
        clause,
    )?;
    beats(
        adapter,
        (space, &refund, at(60)),
        Err(NotBeaten::Ended),
        clause,
    )
    .await?;
    beats(
        adapter,
        (space, &again, at(150)),
        Err(NotBeaten::Ended),
        clause,
    )
    .await?;
    let passed = [
        held.kept_limit("refund", Limit::Deadline, at(60)),
        held.kept_limit("again", Limit::Lost, at(150)),
    ];
    let passed = built(passed.into_iter().collect(), clause)?;
    let limits = limits_of(adapter, &[&held], at(150), clause).await?;
    same(&limits.passed, &passed, clause)?;
    unheld(adapter, space, kit, clause).await?;
    ended_runs(adapter, space, kit, clause).await?;
    in_two_spaces(adapter, (space, other), kit, clause).await
}

/// Holds a beat of an attempt handed out to no worker, which leaves its deadline, and one of it once the worker settled it, which is refused as ended; and one of an attempt that the engine ended before it was handed out, which is refused as unknown.
async fn unheld<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    kit: &Kit,
    clause: Clause,
) -> Result<(), Broken> {
    let at = |seconds| kit.at(15, seconds);
    let mut walk = built(Walk::start(&kit.both, space, "beat-unheld", at(0)), clause)?;
    started(adapter, &walk, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    let (hand_out, record) = built(walk.hand_out("again", None, at(0)), clause)?;
    answers(adapter.hand_out(space, &hand_out).await, &Ok(()), clause)?;
    walk.handed_out(record);
    let again = built(walk.attempt("again"), clause)?.key.clone();
    beats(adapter, (space, &again, at(10)), Ok(()), clause).await?;
    let waits = Limits {
        passed: vec![built(
            walk.kept_limit("refund", Limit::Wait, at(60)),
            clause,
        )?],
        next: Some(at(300)),
    };
    same(
        &limits_of(adapter, &[&walk], at(299), clause).await?,
        &waits,
        clause,
    )?;
    settles(adapter, &mut walk, ("again", &kit.refunded), at(20), clause).await?;
    beats(
        adapter,
        (space, &again, at(30)),
        Err(NotBeaten::Ended),
        clause,
    )
    .await?;
    let settled = Limits {
        passed: waits.passed,
        next: None,
    };
    same(
        &limits_of(adapter, &[&walk], at(300), clause).await?,
        &settled,
        clause,
    )?;
    settles(
        adapter,
        &mut walk,
        ("refund", &kit.no_worker),
        at(300),
        clause,
    )
    .await?;
    let refund = built(walk.attempt("refund"), clause)?.key.clone();
    beats(
        adapter,
        (space, &refund, at(301)),
        Err(NotBeaten::Unknown),
        clause,
    )
    .await
}

/// Holds a beat of an attempt that was handed out, of a run that a write ended, which is refused as ended; and one of an attempt that waited as a write ended its run, which is refused as unknown.
async fn ended_runs<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    kit: &Kit,
    clause: Clause,
) -> Result<(), Broken> {
    let at = |seconds| kit.at(15, seconds);
    let mut handed = built(Walk::start(&kit.thin, space, "beat-ended", at(0)), clause)?;
    let mut waited = built(Walk::start(&kit.thin, space, "beat-waited", at(0)), clause)?;
    for walk in [&mut handed, &mut waited] {
        started(adapter, walk, clause).await?;
        stepped(adapter, walk, clause).await?;
    }
    let (hand_out, record) = built(handed.hand_out("refund", Some(&kit.worker), at(0)), clause)?;
    answers(adapter.hand_out(space, &hand_out).await, &Ok(()), clause)?;
    handed.handed_out(record);
    for (walk, refused) in [(&handed, NotBeaten::Ended), (&waited, NotBeaten::Unknown)] {
        ended_by_a_write(adapter, walk, clause).await?;
        let key = built(walk.attempt("refund"), clause)?.key.clone();
        beats(adapter, (space, &key, at(1)), Err(refused), clause).await?;
    }
    Ok(())
}

/// Holds a beat of an attempt that a worker holds, whose key an attempt of the other space shares, which a worker holds too: it moves the first's limit alone.
async fn in_two_spaces<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    (space, other): (&Space, &Space),
    kit: &Kit,
    clause: Clause,
) -> Result<(), Broken> {
    let at = |seconds| kit.at(15, seconds);
    let mut here = built(Walk::start(&kit.both, space, "beat-spaces", at(0)), clause)?;
    let mut there = built(Walk::start(&kit.both, other, "beat-spaces", at(0)), clause)?;
    for walk in [&mut here, &mut there] {
        started(adapter, walk, clause).await?;
        stepped(adapter, walk, clause).await?;
        let (hand_out, record) = built(walk.hand_out("again", Some(&kit.worker), at(0)), clause)?;
        let handed = adapter.hand_out(&walk.space, &hand_out).await;
        answers(handed, &Ok(()), clause)?;
        walk.handed_out(record);
    }
    let again = built(here.attempt("again"), clause)?.key.clone();
    beats(adapter, (space, &again, at(60)), Ok(()), clause).await?;
    let passed = [
        here.kept_limit("refund", Limit::Wait, at(60)),
        there.kept_limit("refund", Limit::Wait, at(60)),
        there.kept_limit("again", Limit::Lost, at(90)),
        here.kept_limit("again", Limit::Lost, at(150)),
    ];
    let passed = in_order(built(passed.into_iter().collect(), clause)?);
    let limits = limits_of(adapter, &[&here, &there], at(150), clause).await?;
    same(&limits.passed, &passed, clause)
}

/// Asks a beat of the attempt `key` of `space` at `at`, and holds that it was answered as `expected` says.
async fn beats(
    adapter: &impl KeptLiveRuns,
    (space, key, at): (&Space, &AttemptKey, Instant),
    expected: Result<(), NotBeaten>,
    clause: Clause,
) -> Result<(), Broken> {
    answers(adapter.beat(space, key, at).await, &expected, clause)
}
