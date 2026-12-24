// SPDX-License-Identifier: Apache-2.0
//! The suite that each adapter of the port passes: a live run's occurrences are numbered in the order recorded, with the start's `started` first, and taken one at a time; a step, and a hand-out, is kept whole only where the store holds the record that its write was made from; a settlement and a timer's firing count once, and a worker's settlement only of an attempt that was handed out; the ready read gives the attempts whose ready instant came, in its order and as many as asked for; a run that ended keeps nothing that a run goes on from, and refuses every later call; and what is kept in one space is not in another.
//!
//! It walks its runs as a runner does: each started through `KeptRuns`, from the record that the start writes, and each write made by the machine's own steps and records, from the documents and settlements of the runners' fixture and from one document of its own. Its instants are its own, a day apart from one clause to the next, and it reads no clock. Since the store holds every run that an earlier clause left, a clause reads, of what spans runs, the runs that it made alone.

mod attempts;
mod ended;
mod held;
mod made;
mod ready;

use access::Space;
use kept_runs::{Keep, KeptRuns};
use runs::{MaxJobs, Occurrence, RunId, Settled};

use self::attempts::{hand_out, never_handed_out, settled_once};
use self::ended::ended;
use self::held::{answers, built, read, same};
use self::made::{Ended, Made, Walk, taking, unknown_timer};
use self::ready::{ready, ready_of, refunds, waiting};
use crate::{
    KeptLiveRuns, KeptTimer, LiveRun, NotFired, NotHandedOut, NotSettled, NotStepped, Occurrences,
    ReadyAttempts, Timers,
};

/// A clause of the port, in the order in which [`suite`] holds an adapter to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clause {
    /// An empty store holds no live run, no occurrence, no timer and no attempt; and a step, a settlement, a timer's firing and a hand-out of a run that it does not keep are each refused, and keep nothing.
    Empty,
    /// A run that was started and not stepped is live, with nothing taken, and its one occurrence is the start's `started`, at the start's instant.
    Start,
    /// A step is kept: its occurrence is taken, its record written, its attempt kept open with its text, and its timers set at their instants.
    Step,
    /// A run's occurrences are numbered in the order in which they were recorded, whatever their kinds, from 2 after the start's `started`, and each run apart.
    Numbers,
    /// A timer fires once, and the next timer's instant is given.
    FiredOnce,
    /// A step that does not take the next occurrence is refused, and keeps nothing.
    NotNext,
    /// A step made from a record other than the one that the store holds, below it or above it, is refused, and keeps nothing.
    Moved,
    /// An attempt is settled once: a second settlement of it is refused.
    SettledOnce,
    /// A worker's settlement of an attempt that was never handed out is refused as unknown, also once the attempt has ended, and the engine's is recorded; a settlement of an attempt that no step asked for is refused as unknown.
    NeverHandedOut,
    /// The ready read gives, of the kinds asked for, the attempts of live runs that are neither handed out nor ended and whose ready instant came, by their ready instants and then their keys, at most as many as asked for; and the next ready instant.
    Ready,
    /// A hand-out is kept with its record, and one made from a record other than the store's, or of an attempt that has ended, is refused and keeps nothing.
    HandOut,
    /// A run that ended keeps its record, its attempts' keys and their marks, and nothing that it went on from: every later write of the port is refused as ended, whatever else would refuse it, the engine's settlement of an attempt that the run never had among them, and a later write of `KeptRuns` too; but a worker's settlement of an attempt that was never handed out, one that the run never had among them, is refused as unknown.
    Ended,
    /// A run is kept in its space alone: one of the same id in another space is another run.
    Spaces,
}

/// Why [`suite`] does not pass: how an adapter breaks a clause of the port, in the state that the suite arranged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Broken {
    /// It answered that it is unavailable, though what it keeps was arranged to answer.
    Unavailable(Clause),
    /// It answered that what it keeps cannot be read, though the suite kept only what can be.
    Unreadable(Clause),
    /// What it gave is not equal to what the clause says (foundations §3); or, at [`Clause::Empty`], a text of the suite's own or of the runners' fixture is not what it is to be, which the suite finds before it asks the adapter anything.
    Unequal(Clause),
}

/// Holds an adapter of both ports to each clause, in order, and returns why it does not pass at the first clause where it does not.
///
/// The adapter is handed empty, and `space` and `other` are two spaces of it. The suite starts seventeen runs in `space` and one in `other`, of the thin workflow at an order of 500 cents, of two waits, and of its own document, and steps them, settles their attempts, fires their timers, reads which of their attempts are ready, and hands them out.
///
/// # Errors
///
/// Returns [`Broken`] at the first clause that the adapter breaks, or [`Broken::Unequal`] at [`Clause::Empty`] where the suite cannot make what it runs from its texts.
pub async fn suite<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    other: &Space,
) -> Result<(), Broken> {
    let Some(made) = Made::new() else {
        return Err(Broken::Unequal(Clause::Empty));
    };
    empty(adapter, space, &made).await?;
    start(adapter, space, &made).await?;
    step(adapter, space, &made).await?;
    numbers(adapter, space, &made).await?;
    fired_once(adapter, space, &made).await?;
    not_next(adapter, space, &made).await?;
    moved(adapter, space, &made).await?;
    settled_once(adapter, space, &made).await?;
    never_handed_out(adapter, space, &made).await?;
    ready(adapter, space, &made).await?;
    hand_out(adapter, space, &made).await?;
    ended(adapter, space, &made).await?;
    spaces(adapter, space, other, &made).await
}

/// Starts `walk`'s run through `KeptRuns`, and holds that it was kept, at `clause`.
async fn started(adapter: &impl KeptRuns, walk: &Walk<'_>, clause: Clause) -> Result<(), Broken> {
    let kept = adapter.start(&walk.space, walk.kept_start()).await;
    answers(kept, &Ok(Keep::Kept), clause)
}

/// Makes `walk`'s next step, holds that it was kept, at `clause`, and notes it.
async fn stepped(
    adapter: &impl KeptLiveRuns,
    walk: &mut Walk<'_>,
    clause: Clause,
) -> Result<(), Broken> {
    let (step, stepped) = built(walk.next_step(), clause)?;
    let answer = adapter.step(&walk.space, &step).await;
    answers(answer, &Ok(()), clause)?;
    walk.took(stepped);
    Ok(())
}

/// Records `settled` of the attempt at `node` of `walk`'s run at `at`, holds that it was recorded as the run's next occurrence, at `clause`, and notes it.
async fn settles(
    adapter: &impl KeptLiveRuns,
    walk: &mut Walk<'_>,
    (node, settled): (&str, &Settled),
    at: runs::Instant,
    clause: Clause,
) -> Result<(), Broken> {
    let key = built(walk.attempt(node), clause)?.key.clone();
    let answer = (adapter.record_settled(&walk.space, &walk.run, &key, settled, at)).await;
    let occurrence = Occurrence::AttemptSettled {
        key,
        settlement: settled.clone(),
    };
    walk.recorded(occurrence, at);
    let number = built(walk.occurrences().recorded.last(), clause)?.number;
    answers(answer, &Ok(number), clause)
}

/// Records that the timer of the wait `node` of `walk`'s run fired at `at`, holds that it was recorded as the run's next occurrence, at `clause`, and notes it.
async fn fires(
    adapter: &impl KeptLiveRuns,
    walk: &mut Walk<'_>,
    node: &str,
    at: runs::Instant,
    clause: Clause,
) -> Result<(), Broken> {
    let key = walk.timer(node);
    let answer = adapter.record_fired(&walk.space, &walk.run, &key, at).await;
    walk.recorded(Occurrence::TimerFired { key }, at);
    let number = built(walk.occurrences().recorded.last(), clause)?.number;
    answers(answer, &Ok(number), clause)
}

/// Holds that the store holds `walk`'s run as the walk has it: its occurrences, and its record whole.
async fn holds<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    walk: &Walk<'_>,
    clause: Clause,
) -> Result<(), Broken> {
    let occurrences = read(adapter.occurrences(&walk.space, &walk.run).await, clause)?;
    let parts = read(adapter.parts(&walk.space, &walk.run, None).await, clause)?;
    same(
        &(occurrences, parts),
        &(walk.occurrences(), Some(walk.parts())),
        clause,
    )
}

/// Returns the live runs of the store whose ids are among `runs`, in the order given.
async fn live_of(
    adapter: &impl KeptLiveRuns,
    runs: &[&RunId],
    clause: Clause,
) -> Result<Vec<LiveRun>, Broken> {
    let live = read(adapter.live().await, clause)?;
    Ok((live.into_iter())
        .filter(|live| runs.contains(&&live.run))
        .collect())
}

/// Returns the timers of the store whose instant came at or before `until`, of the run `run` alone, and the next instant.
async fn timers_of(
    adapter: &impl KeptLiveRuns,
    run: &RunId,
    until: runs::Instant,
    clause: Clause,
) -> Result<Timers, Broken> {
    let timers = read(adapter.timers(until).await, clause)?;
    Ok(Timers {
        came: (timers.came.into_iter())
            .filter(|timer| timer.run == *run)
            .collect(),
        next: timers.next,
    })
}

/// Holds an empty store to [`Clause::Empty`]: nothing is read of it, and each write of a run that it does not keep is refused by its own case and keeps nothing.
async fn empty(adapter: &impl KeptLiveRuns, space: &Space, made: &Made) -> Result<(), Broken> {
    let clause = Clause::Empty;
    let at = made.at(0, 0);
    let mut ghost = built(Walk::start(&made.thin, space, "ghost", at), clause)?;
    let (step, stepped) = built(ghost.next_step(), clause)?;
    ghost.took(stepped);
    let key = built(ghost.attempt("refund"), clause)?.key.clone();
    let read_all = (
        read(adapter.live().await, clause)?,
        read(adapter.occurrences(space, &ghost.run).await, clause)?,
        read(adapter.timers(made.at(1000, 0)).await, clause)?,
        read(adapter.attempt(space, &key).await, clause)?,
        read(
            adapter
                .ready_attempts(space, &refunds(clause)?, made.at(1000, 0), MaxJobs::MOST)
                .await,
            clause,
        )?,
    );
    let none = (
        Vec::new(),
        Occurrences::default(),
        Timers::default(),
        None,
        ReadyAttempts::default(),
    );
    same(&read_all, &none, clause)?;
    let run = ghost.run.clone();
    answers(
        adapter.step(space, &step).await,
        &Err(NotStepped::NotNext),
        clause,
    )?;
    let settled = adapter.record_settled(space, &run, &key, &made.refunded, at);
    answers(settled.await, &Err(NotSettled::Unknown), clause)?;
    let never = unknown_timer();
    let fired = adapter.record_fired(space, &run, &never, at);
    answers(fired.await, &Err(NotFired::NotSet), clause)?;
    let (hand_out, _) = built(ghost.hand_out("refund", None, at), clause)?;
    let handed = adapter.hand_out(space, &hand_out).await;
    answers(handed, &Err(NotHandedOut::NotReady), clause)?;
    same(&read(adapter.live().await, clause)?, &Vec::new(), clause)
}

/// Holds a run that was started and not stepped to [`Clause::Start`].
async fn start<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    made: &Made,
) -> Result<(), Broken> {
    let clause = Clause::Start;
    let walk = built(
        Walk::start(&made.thin, space, "start", made.at(1, 0)),
        clause,
    )?;
    started(adapter, &walk, clause).await?;
    let live = live_of(adapter, &[&walk.run], clause).await?;
    same(&live, &vec![walk.live()], clause)?;
    holds(adapter, &walk, clause).await
}

/// Holds a step of the thin workflow, which asks for an attempt, and one of two waits, which sets two timers, to [`Clause::Step`].
async fn step<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    made: &Made,
) -> Result<(), Broken> {
    let clause = Clause::Step;
    let at = made.at(2, 0);
    let mut thin = built(Walk::start(&made.thin, space, "step", at), clause)?;
    started(adapter, &thin, clause).await?;
    stepped(adapter, &mut thin, clause).await?;
    holds(adapter, &thin, clause).await?;
    let refund = built(thin.attempt("refund"), clause)?.key.clone();
    let kept = read(adapter.attempt(space, &refund).await, clause)?;
    same(
        &kept,
        &thin.kept_attempt("refund", None, Ended::Open),
        clause,
    )?;
    same(
        &ready_of(adapter, &thin, at, clause).await?,
        &waiting(&thin, &["refund"], clause)?,
        clause,
    )?;

    let mut waits = built(
        Walk::start(&made.two_waits, space, "step-waits", at),
        clause,
    )?;
    started(adapter, &waits, clause).await?;
    stepped(adapter, &mut waits, clause).await?;
    let timers = timers_of(adapter, &waits.run, made.at(2, 120), clause).await?;
    let expected: Option<Vec<KeptTimer>> = ["early", "late"]
        .map(|node| waits.kept_timer(&waits.timer(node)))
        .into_iter()
        .collect();
    same(&timers.came, &built(expected, clause)?, clause)
}

/// Holds three occurrences of two kinds recorded for a run of the suite's own document, and the first of a second run, to [`Clause::Numbers`].
async fn numbers<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    made: &Made,
) -> Result<(), Broken> {
    let clause = Clause::Numbers;
    let mut both = built(
        Walk::start(&made.both, space, "numbers", made.at(3, 0)),
        clause,
    )?;
    started(adapter, &both, clause).await?;
    stepped(adapter, &mut both, clause).await?;
    let refund = ("refund", &made.no_worker);
    settles(adapter, &mut both, refund, made.at(3, 1), clause).await?;
    fires(adapter, &mut both, "pause", made.at(3, 30), clause).await?;
    let again = ("again", &made.no_worker);
    settles(adapter, &mut both, again, made.at(3, 31), clause).await?;
    holds(adapter, &both, clause).await?;

    let mut second = built(
        Walk::start(&made.both, space, "numbers-2", made.at(3, 0)),
        clause,
    )?;
    started(adapter, &second, clause).await?;
    stepped(adapter, &mut second, clause).await?;
    settles(adapter, &mut second, refund, made.at(3, 1), clause).await?;
    holds(adapter, &second, clause).await
}

/// Holds a timer of two waits fired twice, a timer that was never set, and the timers left, to [`Clause::FiredOnce`].
async fn fired_once<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    made: &Made,
) -> Result<(), Broken> {
    let clause = Clause::FiredOnce;
    let mut walk = built(
        Walk::start(&made.two_waits, space, "fired", made.at(4, 0)),
        clause,
    )?;
    started(adapter, &walk, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    fires(adapter, &mut walk, "early", made.at(4, 30), clause).await?;
    for key in [walk.timer("early"), unknown_timer()] {
        let answer = adapter.record_fired(space, &walk.run, &key, made.at(4, 31));
        answers(answer.await, &Err(NotFired::NotSet), clause)?;
    }
    holds(adapter, &walk, clause).await?;
    let late = built(walk.kept_timer(&walk.timer("late")), clause)?;
    let came = timers_of(adapter, &walk.run, made.at(4, 30), clause).await?;
    same(
        &came,
        &Timers {
            came: Vec::new(),
            next: Some(late.at),
        },
        clause,
    )?;
    let left = timers_of(adapter, &walk.run, made.at(4, 120), clause).await?;
    same(&left.came, &vec![late], clause)
}

/// Holds steps of two waits that take the occurrence taken already, and one past the next, to [`Clause::NotNext`].
async fn not_next<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    made: &Made,
) -> Result<(), Broken> {
    let clause = Clause::NotNext;
    let mut walk = built(
        Walk::start(&made.two_waits, space, "not-next", made.at(5, 0)),
        clause,
    )?;
    started(adapter, &walk, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    fires(adapter, &mut walk, "early", made.at(5, 30), clause).await?;
    fires(adapter, &mut walk, "late", made.at(5, 60), clause).await?;
    let (next, _) = built(walk.next_step(), clause)?;
    for taken in [1, 3] {
        let wrong = built(taking(&next, taken), clause)?;
        let answer = adapter.step(space, &wrong).await;
        answers(answer, &Err(NotStepped::NotNext), clause)?;
        holds(adapter, &walk, clause).await?;
        let timers = timers_of(adapter, &walk.run, made.at(5, 120), clause).await?;
        same(&timers.came, &Vec::new(), clause)?;
    }
    stepped(adapter, &mut walk, clause).await?;
    holds(adapter, &walk, clause).await
}

/// Holds a step made from the record before a hand-out, and one made from a record above the store's, to [`Clause::Moved`].
async fn moved<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    made: &Made,
) -> Result<(), Broken> {
    let clause = Clause::Moved;
    let at = made.at(6, 0);
    let mut walk = built(Walk::start(&made.thin, space, "moved", at), clause)?;
    started(adapter, &walk, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    let mut stale = walk.clone();
    let (hand_out, record) = built(walk.hand_out("refund", None, at), clause)?;
    let handed = adapter.hand_out(space, &hand_out).await;
    answers(handed, &Ok(()), clause)?;
    walk.handed_out(record);
    let refunded = ("refund", &made.refunded);
    settles(adapter, &mut walk, refunded, made.at(6, 1), clause).await?;
    let settled = made_last(&walk, clause)?;
    stale.recorded(settled.occurrence, settled.at);
    let (below, _) = built(stale.next_step(), clause)?;
    let above = built(walk.raised_step(), clause)?;
    for wrong in [below, above] {
        let answer = adapter.step(space, &wrong).await;
        answers(answer, &Err(NotStepped::Moved), clause)?;
        holds(adapter, &walk, clause).await?;
        let live = live_of(adapter, &[&walk.run], clause).await?;
        same(&live, &vec![walk.live()], clause)?;
    }
    stepped(adapter, &mut walk, clause).await
}

/// Returns the occurrence that the walk last noted as recorded.
fn made_last(walk: &Walk<'_>, clause: Clause) -> Result<crate::Recorded, Broken> {
    built(walk.occurrences().recorded.last().cloned(), clause)
}

/// Holds one run's id started in both spaces, and stepped in the first alone, to [`Clause::Spaces`].
async fn spaces<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    other: &Space,
    made: &Made,
) -> Result<(), Broken> {
    let clause = Clause::Spaces;
    let at = made.at(12, 0);
    let mut here = built(Walk::start(&made.thin, space, "spaces", at), clause)?;
    let there = built(Walk::start(&made.thin, other, "spaces", at), clause)?;
    started(adapter, &here, clause).await?;
    started(adapter, &there, clause).await?;
    stepped(adapter, &mut here, clause).await?;
    holds(adapter, &here, clause).await?;
    holds(adapter, &there, clause).await?;
    let ready = (
        ready_of(adapter, &here, at, clause).await?,
        ready_of(adapter, &there, at, clause).await?,
    );
    same(
        &ready,
        &(waiting(&here, &["refund"], clause)?, Vec::new()),
        clause,
    )?;
    let mut expected = vec![here.live(), there.live()];
    expected.sort_by(|one, other| one.space.cmp(&other.space));
    same(
        &live_of(adapter, &[&here.run], clause).await?,
        &expected,
        clause,
    )
}
