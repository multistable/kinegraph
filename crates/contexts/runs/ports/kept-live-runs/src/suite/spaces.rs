// SPDX-License-Identifier: Apache-2.0
//! The clause of spaces: a run is kept in its space alone, and so are its attempts and timers, whose keys a run of the same id in another space shares.

use access::Space;
use kept_runs::KeptRuns;
use runs::MaxJobs;

use super::held::{answers, built, read, same};
use super::ready::{ready_of, refunds, waiting};
use super::{Broken, Clause, fires, holds, live_of, settles, started, stepped, timers_of};
use crate::walking::{AttemptStands, Made, Walk};
use crate::{KeptLiveRuns, ReadyAttempts};

/// Holds one run's id of the suite's own document started in both spaces, the other space read before the run's attempts are ready, both stepped, and the first's attempt handed out and settled and its timer fired, to [`Clause::Spaces`].
pub(super) async fn spaces<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    other: &Space,
    made: &Made,
) -> Result<(), Broken> {
    let clause = Clause::Spaces;
    let (before, at) = (made.at(12, 0), made.at(12, 1));
    let mut here = built(Walk::start(&made.both, space, "spaces", at), clause)?;
    let mut there = built(Walk::start(&made.both, other, "spaces", at), clause)?;
    started(adapter, &here, clause).await?;
    started(adapter, &there, clause).await?;
    stepped(adapter, &mut here, clause).await?;
    let kinds = refunds(clause)?;
    let none_there = adapter.ready_attempts(other, &kinds, before, MaxJobs::MOST);
    let none_there = read(none_there.await, clause)?;
    same(&none_there, &ReadyAttempts::default(), clause)?;
    stepped(adapter, &mut there, clause).await?;
    let worker = Some(&made.worker);
    let (hand_out, record) = built(here.hand_out("refund", worker, at), clause)?;
    answers(adapter.hand_out(space, &hand_out).await, &Ok(()), clause)?;
    here.handed_out(record);
    let refunded = ("refund", &made.refunded);
    settles(adapter, &mut here, refunded, made.at(12, 2), clause).await?;
    fires(adapter, &mut here, "pause", made.at(12, 31), clause).await?;
    apart(adapter, (&here, &there), made, clause).await
}

/// Holds that the writes of `here`'s run left `there`'s, of the same id in the other space, as it was: its occurrences and record, its attempt and its timer of the same keys, and its ready attempts.
async fn apart<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    (here, there): (&Walk<'_>, &Walk<'_>),
    made: &Made,
    clause: Clause,
) -> Result<(), Broken> {
    let at = made.at(12, 1);
    holds(adapter, here, clause).await?;
    holds(adapter, there, clause).await?;
    let refund = built(here.attempt("refund"), clause)?.key.clone();
    let kept = (
        read(adapter.attempt(&here.space, &refund).await, clause)?,
        read(adapter.attempt(&there.space, &refund).await, clause)?,
    );
    let as_kept = (
        here.kept_attempt("refund", Some(at), AttemptStands::Ended),
        there.kept_attempt("refund", None, AttemptStands::Open),
    );
    same(&kept, &as_kept, clause)?;
    let ready = (
        ready_of(adapter, here, at, clause).await?,
        ready_of(adapter, there, at, clause).await?,
    );
    let waits = (
        waiting(here, &["again"], clause)?,
        waiting(there, &["refund", "again"], clause)?,
    );
    same(&ready, &waits, clause)?;
    let timers = timers_of(adapter, &[here, there], made.at(12, 120), clause).await?;
    let pause = built(there.kept_timer(&there.timer("pause")), clause)?;
    same(&timers.came, &vec![pause], clause)?;
    let mut expected = vec![here.live(), there.live()];
    expected.sort_by(|one, other| one.space.cmp(&other.space));
    same(
        &live_of(adapter, &[&here.run], clause).await?,
        &expected,
        clause,
    )
}
