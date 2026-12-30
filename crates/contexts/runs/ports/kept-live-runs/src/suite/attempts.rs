// SPDX-License-Identifier: Apache-2.0
//! The clauses of an attempt's life: it is settled once, a worker settles only one that was handed out, and a hand-out is kept only from the record that the store holds.

use access::Space;
use kept_runs::KeptRuns;

use super::held::{answers, built, read, same};
use super::ready::{ready_of, waiting};
use super::{Broken, Clause, holds, settles, started, stepped};
use crate::walking::{AttemptStands, Kit, Walk, unknown_attempt};
use crate::{KeptLiveRuns, NotHandedOut, NotSettled};

/// Holds a second settlement, a worker's and then the engine's, of an attempt that was settled, to [`Clause::SettledOnce`].
pub(super) async fn settled_once<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    kit: &Kit,
) -> Result<(), Broken> {
    let clause = Clause::SettledOnce;
    let at = kit.at(7, 0);
    let mut walk = built(Walk::start(&kit.thin, space, "once", at), clause)?;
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
        kit.at(7, 1),
        clause,
    )
    .await?;
    let key = built(walk.attempt("refund"), clause)?.key.clone();
    for settled in [&kit.refunded, &kit.no_worker] {
        let answer = adapter.record_settled(space, &walk.run, &key, settled, kit.at(7, 2));
        answers(answer.await, &Err(NotSettled::Ended), clause)?;
    }
    holds(adapter, &walk, clause).await?;
    let kept = read(adapter.attempt(space, &key).await, clause)?;
    same(
        &kept,
        &walk.kept_attempt("refund", Some(at), AttemptStands::Ended),
        clause,
    )
}

/// Holds a worker's settlement of an attempt that was never handed out, the engine's after it, a worker's again once the attempt has ended, and settlements of an attempt that no step asked for and of one of a second run of the space, handed out, to [`Clause::NeverHandedOut`].
pub(super) async fn never_handed_out<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    kit: &Kit,
) -> Result<(), Broken> {
    let clause = Clause::NeverHandedOut;
    let at = kit.at(8, 0);
    let mut walk = built(Walk::start(&kit.thin, space, "never", at), clause)?;
    started(adapter, &walk, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    let key = built(walk.attempt("refund"), clause)?.key.clone();
    let given = adapter.record_settled(space, &walk.run, &key, &kit.refunded, kit.at(8, 1));
    answers(given.await, &Err(NotSettled::Unknown), clause)?;
    holds(adapter, &walk, clause).await?;
    same(
        &ready_of(adapter, &walk, kit.at(8, 1), clause).await?,
        &waiting(&walk, &["refund"], clause)?,
        clause,
    )?;
    let kept = read(adapter.attempt(space, &key).await, clause)?;
    same(
        &kept,
        &walk.kept_attempt("refund", None, AttemptStands::Open),
        clause,
    )?;
    settles(
        adapter,
        &mut walk,
        ("refund", &kit.no_worker),
        kit.at(8, 2),
        clause,
    )
    .await?;
    let given = adapter.record_settled(space, &walk.run, &key, &kit.refunded, kit.at(8, 3));
    answers(given.await, &Err(NotSettled::Unknown), clause)?;
    let mut other = built(Walk::start(&kit.thin, space, "never-other", at), clause)?;
    started(adapter, &other, clause).await?;
    stepped(adapter, &mut other, clause).await?;
    let (hand_out, record) = built(other.hand_out("refund", Some(&kit.worker), at), clause)?;
    answers(adapter.hand_out(space, &hand_out).await, &Ok(()), clause)?;
    other.handed_out(record);
    let another_s = built(other.attempt("refund"), clause)?.key.clone();
    for key in [&unknown_attempt(), &another_s] {
        for settled in [&kit.refunded, &kit.no_worker] {
            let answer = adapter.record_settled(space, &walk.run, key, settled, at);
            answers(answer.await, &Err(NotSettled::Unknown), clause)?;
        }
    }
    holds(adapter, &walk, clause).await?;
    holds(adapter, &other, clause).await?;
    let kept = read(adapter.attempt(space, &another_s).await, clause)?;
    let open = other.kept_attempt("refund", Some(at), AttemptStands::Open);
    same(&kept, &open, clause)
}

/// Holds hand-outs of the suite's own document, kept, made from the record before the last and from one above the store's, and of an attempt that the engine ended, to [`Clause::HandOut`].
pub(super) async fn hand_out<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    kit: &Kit,
) -> Result<(), Broken> {
    let clause = Clause::HandOut;
    let at = kit.at(10, 0);
    let mut walk = built(Walk::start(&kit.both, space, "hand", at), clause)?;
    started(adapter, &walk, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    let stale = walk.clone();
    let worker = Some(&kit.worker);
    let (refund, record) = built(walk.hand_out("refund", worker, at), clause)?;
    answers(adapter.hand_out(space, &refund).await, &Ok(()), clause)?;
    walk.handed_out(record);
    holds(adapter, &walk, clause).await?;
    let again_alone = waiting(&walk, &["again"], clause)?;
    same(
        &ready_of(adapter, &walk, at, clause).await?,
        &again_alone,
        clause,
    )?;
    let key = |node| built(walk.attempt(node), clause).map(|attempt| attempt.key.clone());
    let kept = read(adapter.attempt(space, &key("refund")?).await, clause)?;
    same(
        &kept,
        &walk.kept_attempt("refund", Some(at), AttemptStands::Open),
        clause,
    )?;

    let (below, _) = built(stale.hand_out("again", None, at), clause)?;
    let above = built(walk.raised_hand_out("again", None, at), clause)?;
    for wrong in [below, above] {
        let answer = adapter.hand_out(space, &wrong).await;
        answers(answer, &Err(NotHandedOut::OtherRecord), clause)?;
        holds(adapter, &walk, clause).await?;
        let ready = ready_of(adapter, &walk, at, clause).await?;
        let kept = read(adapter.attempt(space, &key("again")?).await, clause)?;
        let open = walk.kept_attempt("again", None, AttemptStands::Open);
        same(&(ready, kept), &(again_alone.clone(), open), clause)?;
    }

    settles(
        adapter,
        &mut walk,
        ("again", &kit.no_worker),
        kit.at(10, 1),
        clause,
    )
    .await?;
    let (again, _) = built(walk.hand_out("again", None, kit.at(10, 2)), clause)?;
    let answer = adapter.hand_out(space, &again).await;
    answers(answer, &Err(NotHandedOut::NotWaiting), clause)?;
    holds(adapter, &walk, clause).await?;

    let mut second = built(Walk::start(&kit.both, space, "hand-2", at), clause)?;
    started(adapter, &second, clause).await?;
    stepped(adapter, &mut second, clause).await?;
    let (refund, record) = built(second.hand_out("refund", None, at), clause)?;
    answers(adapter.hand_out(space, &refund).await, &Ok(()), clause)?;
    second.handed_out(record);
    holds(adapter, &second, clause).await
}
