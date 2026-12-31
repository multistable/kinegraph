// SPDX-License-Identifier: Apache-2.0
//! The clauses of a step that is refused: one that does not take the next occurrence recorded, and one made from a record other than the store's; each keeps nothing.

use access::Space;
use kept_runs::KeptRuns;
use runs::Occurrence;

use super::held::{answers, built, read, same};
use super::ready::ready_of;
use super::{Broken, Clause, fires, holds, live_of, settles, started, stepped, timers_of};
use crate::walking::{Kit, Walk, taking};
use crate::{KeptLiveRuns, NotStepped, Write};

/// Holds steps of two waits that take the occurrence taken already, one past the next, and the next where it is not recorded, to [`Clause::NotNext`].
pub(super) async fn not_next<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    kit: &Kit,
) -> Result<(), Broken> {
    let clause = Clause::NotNext;
    let mut walk = built(
        Walk::start(&kit.two_waits, space, "not-next", kit.at(5, 0)),
        clause,
    )?;
    started(adapter, &walk, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    fires(adapter, &mut walk, "early", kit.at(5, 30), clause).await?;
    fires(adapter, &mut walk, "late", kit.at(5, 60), clause).await?;
    let (next, _) = built(walk.next_step(), clause)?;
    for taken in [1, 3] {
        let wrong = built(taking(&next, taken), clause)?;
        let answer = adapter.step(space, &wrong).await;
        answers(answer, &Err(NotStepped::NotNext), clause)?;
        holds(adapter, &walk, clause).await?;
        let timers = timers_of(adapter, &[&walk], kit.at(5, 120), clause).await?;
        same(&timers.came, &Vec::new(), clause)?;
    }
    stepped(adapter, &mut walk, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    let mut ahead = walk.clone();
    let fired = Occurrence::TimerFired {
        key: walk.timer("after_early"),
    };
    ahead.recorded(fired, kit.at(5, 62));
    let (unrecorded, _) = built(ahead.next_step(), clause)?;
    let answer = adapter.step(space, &unrecorded).await;
    answers(answer, &Err(NotStepped::NotNext), clause)?;
    holds(adapter, &walk, clause).await?;
    let live = live_of(adapter, &[&walk.run], clause).await?;
    same(&live, &vec![walk.live()], clause)
}

/// Holds a step made from the record before a hand-out, and one made from a record above the store's, to [`Clause::OtherRecord`]. The attempt is settled as `shop.busy`, so that each refused step would open a retry.
pub(super) async fn other_record<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    kit: &Kit,
) -> Result<(), Broken> {
    let clause = Clause::OtherRecord;
    let at = kit.at(6, 0);
    let mut walk = built(Walk::start(&kit.thin, space, "other-record", at), clause)?;
    started(adapter, &walk, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    let mut stale = walk.clone();
    let (hand_out, record) = built(walk.hand_out("refund", None, at), clause)?;
    let handed = adapter.hand_out(space, &hand_out).await;
    answers(handed, &Ok(()), clause)?;
    walk.handed_out(record);
    let busy = ("refund", &kit.busy);
    settles(adapter, &mut walk, busy, kit.at(6, 1), clause).await?;
    let settled = built(walk.occurrences().recorded.last().cloned(), clause)?;
    stale.recorded(settled.occurrence, settled.at);
    let (below, _) = built(stale.next_step(), clause)?;
    let above = built(walk.raised_step(), clause)?;
    let retry = (below.writes().iter()).find_map(|write| match write {
        Write::Attempt(attempt) => Some(attempt.key.clone()),
        Write::NoRunner(_) | Write::Timer { key: _, at: _ } => None,
    });
    let retry = built(retry, clause)?;
    for wrong in [below, above] {
        let answer = adapter.step(space, &wrong).await;
        answers(answer, &Err(NotStepped::OtherRecord), clause)?;
        holds(adapter, &walk, clause).await?;
        let live = live_of(adapter, &[&walk.run], clause).await?;
        same(&live, &vec![walk.live()], clause)?;
        let kept = read(adapter.attempt(space, &retry).await, clause)?;
        let ready = ready_of(adapter, &walk, kit.at(6, 60), clause).await?;
        same(&(kept, ready), &(None, Vec::new()), clause)?;
    }
    stepped(adapter, &mut walk, clause).await
}
