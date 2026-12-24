// SPDX-License-Identifier: Apache-2.0
//! The clause of the ready read: which attempts a worker may be handed, in which order, how many, and when the next is ready.

use access::Space;
use graphs::KindAndVersion;
use kept_runs::KeptRuns;
use runs::{Instant, MaxJobs, RunId};

use super::held::{answers, built, read, same};
use super::{Broken, Clause, settles, started, stepped};
use crate::walking::{Made, Walk};
use crate::{KeptLiveRuns, ReadyAttempt, ReadyAttempts};

/// Holds the ready read to [`Clause::Ready`], over two runs of the suite's own document and one of the thin workflow whose first attempt was retried.
///
/// The run whose id sorts after the other's is started a second before it, so the order of the ready instants and that of the keys differ; within each run, `refund` and `again` are ready at one instant. The thin run's first attempt is handed out and settled as `shop.busy` two seconds in, so the step that takes it opens a second attempt that is ready only after the manifest's retry, a second and a half later. The earlier run's `again` is then ended by the engine, as `attempt.no_worker`, with no hand-out. A second thin run, started three seconds in, has its attempt waiting, ready before that retry, when a write of the port that keeps the runs ends it: no attempt of it is ready, and its ready instant is not the next.
pub(super) async fn ready<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    made: &Made,
) -> Result<(), Broken> {
    let clause = Clause::Ready;
    let (first, second, third) = (made.at(9, 0), made.at(9, 1), made.at(9, 2));
    let mut earlier = built(Walk::start(&made.both, space, "ready-b", first), clause)?;
    let mut later = built(Walk::start(&made.both, space, "ready-a", second), clause)?;
    let mut retried = built(Walk::start(&made.thin, space, "ready-c", first), clause)?;
    for walk in [&mut earlier, &mut later, &mut retried] {
        started(adapter, walk, clause).await?;
        stepped(adapter, walk, clause).await?;
    }
    let worker = Some(&made.worker);
    let (hand_out, record) = built(retried.hand_out("refund", worker, first), clause)?;
    answers(adapter.hand_out(space, &hand_out).await, &Ok(()), clause)?;
    retried.handed_out(record);
    settles(adapter, &mut retried, ("refund", &made.busy), third, clause).await?;
    stepped(adapter, &mut retried, clause).await?;
    let retry = built(retried.attempt("refund"), clause)?.not_before;
    let no_worker = ("again", &made.no_worker);
    settles(adapter, &mut earlier, no_worker, third, clause).await?;
    let ended = ended_waiting(adapter, space, made, clause).await?;

    let kinds = refunds(clause)?;
    let runs = [&earlier.run, &later.run, &retried.run, &ended];
    let mut both = waiting(&earlier, &["refund"], clause)?;
    both.extend(waiting(&later, &["refund", "again"], clause)?);
    let most = adapter.ready_attempts(space, &kinds, third, MaxJobs::MOST);
    let most = read(most.await, clause)?;
    same(
        &(of_runs(&most, &runs), most.next),
        &(both.clone(), Some(retry)),
        clause,
    )?;
    let fewest = adapter.ready_attempts(space, &kinds, third, MaxJobs::FEWEST);
    let first_alone = ReadyAttempts {
        attempts: most.attempts.into_iter().take(1).collect(),
        next: most.next,
    };
    same(&read(fewest.await, clause)?, &first_alone, clause)?;
    let another = [built(KindAndVersion::written("shop.refund@2"), clause)?];
    let none = adapter.ready_attempts(space, &another, third, MaxJobs::MOST);
    same(
        &read(none.await, clause)?,
        &ReadyAttempts::default(),
        clause,
    )?;

    let at_retry = adapter.ready_attempts(space, &kinds, retry, MaxJobs::MOST);
    both.extend(waiting(&retried, &["refund"], clause)?);
    same(
        &of_runs(&read(at_retry.await, clause)?, &runs),
        &both,
        clause,
    )
}

/// Starts a run of the thin workflow three seconds into the clause's day, makes its first step, which opens its attempt, and ends it, with that attempt waiting, by a write of the port that keeps the runs; holds that the attempt is kept with no text, as the end of a run leaves every attempt's; and returns the run's id.
async fn ended_waiting<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    made: &Made,
    clause: Clause,
) -> Result<RunId, Broken> {
    let mut walk = built(
        Walk::start(&made.thin, space, "ready-d", made.at(9, 3)),
        clause,
    )?;
    started(adapter, &walk, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    let mut end = built(walk.past(), clause)?;
    end.ends = true;
    answers(adapter.write(space, &walk.run, &end).await, &Ok(()), clause)?;
    let key = built(walk.attempt("refund"), clause)?.key.clone();
    let kept = read(adapter.attempt(space, &key).await, clause)?;
    let text = kept.map(|kept| (kept.run, kept.attempt));
    same(&text, &Some((walk.run.clone(), None)), clause)?;
    Ok(walk.run)
}

/// Returns the kinds of every attempt that the suite's documents ask for: `shop.refund@1`.
pub(super) fn refunds(clause: Clause) -> Result<Vec<KindAndVersion>, Broken> {
    built(KindAndVersion::written("shop.refund@1"), clause).map(|kind| vec![kind])
}

/// Returns the attempts of `walk`'s run that the store's ready read gives in its space at `now`, of the suite's kinds, at most [`MaxJobs::MOST`], in the order given.
pub(super) async fn ready_of(
    adapter: &impl KeptLiveRuns,
    walk: &Walk<'_>,
    now: Instant,
    clause: Clause,
) -> Result<Vec<ReadyAttempt>, Broken> {
    let kinds = refunds(clause)?;
    let ready = adapter.ready_attempts(&walk.space, &kinds, now, MaxJobs::MOST);
    Ok(of_runs(&read(ready.await, clause)?, &[&walk.run]))
}

/// Returns the attempts of `ready` whose runs are among `runs`, in the order given.
pub(super) fn of_runs(ready: &ReadyAttempts, runs: &[&RunId]) -> Vec<ReadyAttempt> {
    (ready.attempts.iter())
        .filter(|attempt| runs.contains(&&attempt.run))
        .cloned()
        .collect()
}

/// Returns the newest attempts of `walk`'s run at `nodes` as the ready read gives them: by their ready instants, then their keys.
pub(super) fn waiting(
    walk: &Walk<'_>,
    nodes: &[&str],
    clause: Clause,
) -> Result<Vec<ReadyAttempt>, Broken> {
    let waiting = (nodes.iter()).map(|node| {
        walk.attempt(node).map(|attempt| ReadyAttempt {
            run: walk.run.clone(),
            attempt: attempt.clone(),
        })
    });
    let mut waiting: Vec<ReadyAttempt> = built(waiting.collect(), clause)?;
    waiting.sort_by(|one, other| {
        (one.attempt.not_before, &one.attempt.key)
            .cmp(&(other.attempt.not_before, &other.attempt.key))
    });
    Ok(waiting)
}
