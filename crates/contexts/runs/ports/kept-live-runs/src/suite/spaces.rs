// SPDX-License-Identifier: Apache-2.0
//! The clause of spaces: a run is kept in its space alone, and so are its attempts and timers, whose keys a run of the same id in another space shares; and a run ends alone, and takes nothing from another of its id or of its space.

use access::Space;
use kept_runs::KeptRuns;
use runs::MaxJobs;

use super::held::{answers, built, read, same};
use super::limits::ended_by_a_write;
use super::ready::{ready_of, refunds, waiting};
use super::{Broken, Clause, fires, holds, live_of, settles, started, stepped, timers_of};
use crate::walking::{AttemptStands, Kit, Walk};
use crate::{KeptLiveRuns, NotFired, ReadyAttempts};

/// Holds one run's id of the suite's own document started in both spaces, the other space read before the run's attempts are ready, both stepped, and the first's attempt handed out and settled and its timer fired; and then the first stepped again and ended by a write, beside the second and another run of its own space; and last a run of the thin workflow ended by its own step beside the same two, to [`Clause::Spaces`].
pub(super) async fn spaces<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    other: &Space,
    kit: &Kit,
) -> Result<(), Broken> {
    let clause = Clause::Spaces;
    let (before, at) = (kit.at(12, 0), kit.at(12, 1));
    let mut here = built(Walk::start(&kit.both, space, "spaces", at), clause)?;
    let mut there = built(Walk::start(&kit.both, other, "spaces", at), clause)?;
    started(adapter, &here, clause).await?;
    started(adapter, &there, clause).await?;
    stepped(adapter, &mut here, clause).await?;
    let kinds = refunds(clause)?;
    let none_there = adapter.ready_attempts(other, &kinds, before, MaxJobs::MOST, &[]);
    let none_there = read(none_there.await, clause)?;
    same(&none_there, &ReadyAttempts::default(), clause)?;
    stepped(adapter, &mut there, clause).await?;
    let worker = Some(&kit.worker);
    let (hand_out, record) = built(here.hand_out("refund", worker, at), clause)?;
    answers(adapter.hand_out(space, &hand_out).await, &Ok(()), clause)?;
    here.handed_out(record);
    let refunded = ("refund", &kit.refunded);
    settles(adapter, &mut here, refunded, kit.at(12, 2), clause).await?;
    fires(adapter, &mut here, "pause", kit.at(12, 31), clause).await?;
    apart(adapter, (&here, &there), kit, clause).await?;

    let mut beside = built(Walk::start(&kit.both, space, "spaces-beside", at), clause)?;
    started(adapter, &beside, clause).await?;
    stepped(adapter, &mut beside, clause).await?;
    for walk in [&mut there, &mut beside] {
        let no_worker = ("refund", &kit.no_worker);
        settles(adapter, walk, no_worker, kit.at(12, 32), clause).await?;
    }
    stepped(adapter, &mut here, clause).await?;
    ended_alone(adapter, &here, [&there, &beside], kit, clause).await?;
    ended_by_a_step(adapter, [&there, &beside], kit, clause).await
}

/// Holds that each of `here`'s run, `there`'s, of the same id in the other space, and `beside`'s, of `here`'s space, is read as taken as far as its own steps went, `here`'s one further than the others; and that a write which ends `here`'s leaves of each of the others what it goes on from: an occurrence that no step took, an open attempt and a set timer.
async fn ended_alone<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    here: &Walk<'_>,
    [there, beside]: [&Walk<'_>; 2],
    kit: &Kit,
    clause: Clause,
) -> Result<(), Broken> {
    let walks = [here, there, beside];
    let mut live = walks.map(Walk::live).to_vec();
    live.sort_by(|one, other| (&one.space, &one.run.0).cmp(&(&other.space, &other.run.0)));
    let runs = walks.map(|walk| &walk.run);
    same(&live_of(adapter, &runs, clause).await?, &live, clause)?;
    ended_by_a_write(adapter, here, clause).await?;
    undisturbed(adapter, [there, beside], kit, clause).await
}

/// Holds that a step which ends a run leaves of each of `there`'s and `beside`'s what it goes on from: the run is one of the thin workflow, in `there`'s space and of `beside`'s id, and its last step ends it, so that of the two of that id `beside`'s alone is live.
async fn ended_by_a_step<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    [there, beside]: [&Walk<'_>; 2],
    kit: &Kit,
    clause: Clause,
) -> Result<(), Broken> {
    let (space, at) = (&there.space, kit.at(12, 33));
    let mut thin = built(Walk::start(&kit.thin, space, &beside.run.0, at), clause)?;
    started(adapter, &thin, clause).await?;
    stepped(adapter, &mut thin, clause).await?;
    let (hand_out, record) = built(thin.hand_out("refund", Some(&kit.worker), at), clause)?;
    answers(adapter.hand_out(space, &hand_out).await, &Ok(()), clause)?;
    thin.handed_out(record);
    let refunded = ("refund", &kit.refunded);
    settles(adapter, &mut thin, refunded, kit.at(12, 34), clause).await?;
    stepped(adapter, &mut thin, clause).await?;
    let live = live_of(adapter, &[&thin.run], clause).await?;
    same(&live, &vec![beside.live()], clause)?;
    undisturbed(adapter, [there, beside], kit, clause).await
}

/// Holds that each of `walks`' runs, which stand alike, is left what it goes on from: an occurrence that no step took, an open attempt and a set timer.
async fn undisturbed<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    walks: [&Walk<'_>; 2],
    kit: &Kit,
    clause: Clause,
) -> Result<(), Broken> {
    for walk in walks {
        holds(adapter, walk, clause).await?;
        let timers = timers_of(adapter, &[walk], kit.at(12, 120), clause).await?;
        let pause = built(walk.kept_timer(&walk.timer("pause")), clause)?;
        same(&timers.came, &vec![pause], clause)?;
        let again = built(walk.attempt("again"), clause)?.key.clone();
        let kept = read(adapter.attempt(&walk.space, &again).await, clause)?;
        let open = walk.kept_attempt("again", None, AttemptStands::Open);
        same(&kept, &open, clause)?;
    }
    Ok(())
}

/// Holds that the timer that `here`'s run fired is not set for it again, though `there`'s of its key is set; and that the writes of `here`'s run left `there`'s, of the same id in the other space, as it was: its occurrences and record, its attempt and its timer of the same keys, and its ready attempts.
async fn apart<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    (here, there): (&Walk<'_>, &Walk<'_>),
    kit: &Kit,
    clause: Clause,
) -> Result<(), Broken> {
    let at = kit.at(12, 1);
    let pause = built(there.kept_timer(&there.timer("pause")), clause)?;
    let fired = adapter.record_fired(&here.space, &here.run, &pause.key, kit.at(12, 32));
    answers(fired.await, &Err(NotFired::NotSet), clause)?;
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
    let timers = timers_of(adapter, &[here, there], kit.at(12, 120), clause).await?;
    same(&timers.came, &vec![pause], clause)?;
    let mut expected = vec![here.live(), there.live()];
    expected.sort_by(|one, other| one.space.cmp(&other.space));
    same(
        &live_of(adapter, &[&here.run], clause).await?,
        &expected,
        clause,
    )
}
