// SPDX-License-Identifier: Apache-2.0
//! The suite that each adapter of the port passes: a live run's occurrences are numbered in the order recorded, with the start's `started` first, and taken one at a time; a step, and a hand-out, is kept whole only where the store holds the record that its write was made from; a settlement and a timer's firing count once, each of an attempt or a timer of the run that it names alone, and a worker's settlement only of an attempt that was handed out; the ready read gives the attempts whose ready instant came, in its order and as many as asked for, and leaves out the runs that it is asked to; a run that ended is no longer live, and refuses every later call as ended, but a worker's settlement of an attempt that was never handed out; what is kept in one space is not in another, and a run ends alone; the limits' read gives the attempts whose first limit passed, as the port's own function works each out, in its order and in every space; a beat moves an attempt's 90 seconds alone, of an attempt of its space that a worker holds and that has not ended at the beat's instant; a message is recorded whole as the run's next occurrence, whatever its id; and an attempt at the work of a mounted process, which nothing runs, is settled in the step that asks for it, as the run's next occurrence, and nothing of it is kept.
//!
//! It walks its runs as a runner does: each started through `KeptRuns`, from the record that the start writes, and each write made by the machine's own steps and records, from the documents and settlements of the runners' fixture and from two documents of its own. Its instants are its own, a day apart from one clause to the next, and it reads no clock. Since the store holds every run that an earlier clause left, a clause reads, of what spans runs, the runs that it made alone.

mod attempts;
mod beats;
mod ended;
mod held;
mod limits;
mod messages;
mod no_runner;
mod ready;
mod spaces;
mod steps;

use access::Space;
use kept_runs::{Keep, KeptRuns};
use runs::{MaxJobs, Occurrence, RunId, Settled};

use self::attempts::{hand_out, never_handed_out, settled_once};
use self::beats::beat;
use self::ended::ended;
use self::held::{answers, built, read, same};
use self::limits::limits;
use self::messages::{message, sent};
use self::no_runner::no_runner;
use self::ready::{left_out, ready, ready_of, refunds, waiting};
use self::spaces::spaces;
use self::steps::{not_next, other_record};
use crate::walking::{AttemptStands, Kit, Walk, unknown_timer};
use crate::{
    KeptLiveRuns, KeptTimer, LiveRun, NotFired, NotHandedOut, NotRecorded, NotSettled, NotStepped,
    Occurrences, ReadyAttempts, Timers,
};

/// A clause of the port, in the order in which [`suite`] holds an adapter to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clause {
    /// An empty store holds no live run, no occurrence, no timer and no attempt; and a step, a settlement, a timer's firing, a message and a hand-out of a run that it does not keep are each refused, and keep nothing.
    Empty,
    /// A run that was started and not stepped is live, with nothing taken, and its one occurrence is the start's `started`, at the start's instant; the live runs of one space come in the order of their ids.
    Start,
    /// A step is kept: its occurrence is taken, its record written, its attempt kept open with its text, and its timers set at their instants; the timers of one instant are read in the order of their keys.
    Step,
    /// A run's occurrences are numbered in the order in which they were recorded, whatever their kinds, from 2 after the start's `started`, and each run apart.
    Numbers,
    /// A timer fires once, and for its own run alone: a firing that names another run's timer is refused as not set, and leaves that timer set. The next timer's instant is given, and at that instant the timer is read among those whose instant came.
    FiredOnce,
    /// A step that does not take the next occurrence, or takes one that is not recorded, is refused, and keeps nothing.
    NotNext,
    /// A step made from a record other than the one that the store holds, below it or above it, is refused, and keeps nothing: not its taking, and not an attempt that its commands write.
    OtherRecord,
    /// An attempt is settled once: a second settlement of it is refused.
    SettledOnce,
    /// A worker's settlement of an attempt that was never handed out is refused as unknown, also once the attempt has ended, and the engine's is recorded; a settlement of an attempt that no step of the run asked for is refused as unknown, also where a step of another run did, whose attempt it leaves as it was.
    NeverHandedOut,
    /// The ready read gives, of the kinds asked for, the attempts of live runs that are neither handed out nor ended and whose ready instant came, by their ready instants and then their keys, at most as many as asked for; and the next ready instant, among the attempts of live runs alone. An attempt that the engine ended with no hand-out is not ready.
    Ready,
    /// A hand-out is kept with its record, and one made from a record other than the store's, below it or above it, or of an attempt that has ended, is refused and keeps nothing.
    HandOut,
    /// A run that ended keeps its record, its attempts' keys and their marks, and none of what it went on from is read: every later write of the port is refused as ended, whatever else would refuse it, the engine's settlement of an attempt that the run never had among them, and a later write of `KeptRuns` too; but a worker's settlement of an attempt that was never handed out, one that the run never had and one that the engine settled with no hand-out among them, is refused as unknown.
    Ended,
    /// A run is kept in its space alone: one of the same id in another space is another run, whose attempts and timers of the same keys a write of the first leaves as they were, and does not take for the first's: a timer that the first fired is not set for it again while the other's is set; and each is read as taken as far as its own steps went; and the next ready instant of a space is of its own attempts alone. A run that ends takes nothing from another, of its id in another space or of its own space, of what that one goes on from.
    Spaces,
    /// The ready read leaves out the runs that it is asked to: of two runs with a ready attempt each, a read that leaves the first out gives the second's attempt alone, and as the next ready instant the second's, not the first's.
    LeftOut,
    /// The limits' read gives, in every space, each attempt that has not ended, of a run that has not ended, whose first limit is at or before the instant asked for, one at that instant among them, by those instants, then their keys, then their spaces; and the first limit after it. An attempt that waits passes its wait, its `timeout_seconds` after its ready instant; one handed out to a worker the earlier of its 90 seconds and its deadline; and one handed out to no worker its deadline alone.
    Limits,
    /// A beat of an attempt that a worker holds moves its 90 seconds, and not those of an attempt of its key in another space, counted from the later of its hand-out's instant and its latest beat's, so that a beat at an instant before the latest's leaves them; a beat leaves a deadline as it is; a beat of an attempt that the space does not keep, also where another space keeps one of its key, or that was never handed out, whether it or its run has ended or not, is refused as unknown; and a beat of one that has ended at the beat's instant, settled, of a run that ended, or whose first limit is at or before that instant, is refused as ended. Each refused beat moves nothing.
    Beat,
    /// A message is recorded as the run's next occurrence, whole, at its instant, numbered after each that was recorded before it, a settlement among them, and before each after it; a second of its id is recorded too, under a number of its own; and each is taken by a step as any other occurrence is. A message of a run that was started and not stepped is numbered 2, after the start's `started`, and takes nothing: the run's first step takes that `started`, and its second the message. A message names a run of its space alone: one of an id that another space keeps, and its own does not, is refused as of a run that is not kept, and the other space's run stands as it stood.
    Message,
    /// A step that settles the attempt at the work of a mounted process, which nothing runs, records that settlement as the run's next occurrence, after each that was recorded before it, so that two of one step have two numbers, in the step's order, at the write's instant, and does not take it: whoever reads the run finds it there, and a later step takes it. It keeps nothing of the attempt: the ready read gives it for no worker of its kind; a hand-out of it is refused as not waiting, and a beat and a worker's settlement of it as unknown; and the limits' read gives no limit of it. The step is kept whole or not at all: one made from a record other than the store's records nothing.
    NoRunner,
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
/// The adapter is handed empty, and `space` and `other` are two spaces of it. The suite starts its runs in `space`, and in `other` those that hold what tells two spaces apart and what a read of every space gives, of the thin workflow at an order of 500 cents, of two waits, and of its own two documents, and steps them, settles their attempts, fires their timers, records messages sent to them, reads which of their attempts are ready and whose limits passed, hands them out, and beats for them.
///
/// # Errors
///
/// Returns [`Broken`] at the first clause that the adapter breaks, or [`Broken::Unequal`] at [`Clause::Empty`] where the suite cannot make what it runs from its texts.
pub async fn suite<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    other: &Space,
) -> Result<(), Broken> {
    let Some(kit) = Kit::new() else {
        return Err(Broken::Unequal(Clause::Empty));
    };
    empty(adapter, space, &kit).await?;
    start(adapter, space, &kit).await?;
    step(adapter, space, &kit).await?;
    numbers(adapter, space, &kit).await?;
    fired_once(adapter, space, &kit).await?;
    not_next(adapter, space, &kit).await?;
    other_record(adapter, space, &kit).await?;
    settled_once(adapter, space, &kit).await?;
    never_handed_out(adapter, space, &kit).await?;
    ready(adapter, space, &kit).await?;
    hand_out(adapter, space, &kit).await?;
    ended(adapter, space, &kit).await?;
    spaces(adapter, space, other, &kit).await?;
    left_out(adapter, space, &kit).await?;
    limits(adapter, space, other, &kit).await?;
    beat(adapter, space, other, &kit).await?;
    message(adapter, space, other, &kit).await?;
    no_runner(adapter, space, &kit).await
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
    walk.stepped(stepped);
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

/// Returns the timers of the store whose instant came at or before `until`, of the runs of `walks` alone, each in its space, and the next instant.
async fn timers_of(
    adapter: &impl KeptLiveRuns,
    walks: &[&Walk<'_>],
    until: runs::Instant,
    clause: Clause,
) -> Result<Timers, Broken> {
    let timers = read(adapter.timers(until).await, clause)?;
    let of_walks = |timer: &KeptTimer| {
        (walks.iter()).any(|walk| walk.space == timer.space && walk.run == timer.run)
    };
    Ok(Timers {
        came: timers.came.into_iter().filter(of_walks).collect(),
        next: timers.next,
    })
}

/// Holds an empty store to [`Clause::Empty`]: nothing is read of it, and each write of a run that it does not keep is refused by its own case and keeps nothing.
async fn empty(adapter: &impl KeptLiveRuns, space: &Space, kit: &Kit) -> Result<(), Broken> {
    let clause = Clause::Empty;
    let at = kit.at(0, 0);
    let mut ghost = built(Walk::start(&kit.thin, space, "ghost", at), clause)?;
    let (step, stepped) = built(ghost.next_step(), clause)?;
    ghost.stepped(stepped);
    let key = built(ghost.attempt("refund"), clause)?.key.clone();
    let read_all = (
        read(adapter.live().await, clause)?,
        read(adapter.occurrences(space, &ghost.run).await, clause)?,
        read(adapter.timers(kit.at(1000, 0)).await, clause)?,
        read(adapter.attempt(space, &key).await, clause)?,
        read(
            adapter
                .ready_attempts(
                    space,
                    &refunds(clause)?,
                    kit.at(1000, 0),
                    MaxJobs::MOST,
                    &[],
                )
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
    let settled = adapter.record_settled(space, &run, &key, &kit.refunded, at);
    answers(settled.await, &Err(NotSettled::Unknown), clause)?;
    let never = unknown_timer();
    let fired = adapter.record_fired(space, &run, &never, at);
    answers(fired.await, &Err(NotFired::NotSet), clause)?;
    let told = sent("m1");
    let recorded = adapter.record_message(space, &run, &told, at);
    answers(recorded.await, &Err(NotRecorded::NotKept), clause)?;
    let (hand_out, _) = built(ghost.hand_out("refund", None, at), clause)?;
    let handed = adapter.hand_out(space, &hand_out).await;
    answers(handed, &Err(NotHandedOut::NotWaiting), clause)?;
    same(&read(adapter.live().await, clause)?, &Vec::new(), clause)
}

/// Holds two runs of one space that were started and not stepped, the one whose id sorts after the other's started first, to [`Clause::Start`].
async fn start<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    kit: &Kit,
) -> Result<(), Broken> {
    let clause = Clause::Start;
    let at = kit.at(1, 0);
    let second = built(Walk::start(&kit.thin, space, "start-b", at), clause)?;
    let first = built(Walk::start(&kit.thin, space, "start-a", at), clause)?;
    started(adapter, &second, clause).await?;
    started(adapter, &first, clause).await?;
    let live = live_of(adapter, &[&second.run, &first.run], clause).await?;
    same(&live, &vec![first.live(), second.live()], clause)?;
    holds(adapter, &first, clause).await?;
    holds(adapter, &second, clause).await
}

/// Holds a step of the thin workflow, which asks for an attempt, and one of each of two runs of two waits started at one instant, which each set two timers, to [`Clause::Step`].
async fn step<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    kit: &Kit,
) -> Result<(), Broken> {
    let clause = Clause::Step;
    let at = kit.at(2, 0);
    let mut thin = built(Walk::start(&kit.thin, space, "step", at), clause)?;
    started(adapter, &thin, clause).await?;
    stepped(adapter, &mut thin, clause).await?;
    holds(adapter, &thin, clause).await?;
    let refund = built(thin.attempt("refund"), clause)?.key.clone();
    let kept = read(adapter.attempt(space, &refund).await, clause)?;
    same(
        &kept,
        &thin.kept_attempt("refund", None, AttemptStands::Open),
        clause,
    )?;
    same(
        &ready_of(adapter, &thin, at, clause).await?,
        &waiting(&thin, &["refund"], clause)?,
        clause,
    )?;

    let waits = Walk::start(&kit.two_waits, space, "step-waits-b", at);
    let mut waits = built(waits, clause)?;
    let other = Walk::start(&kit.two_waits, space, "step-waits-a", at);
    let mut other = built(other, clause)?;
    for walk in [&mut waits, &mut other] {
        started(adapter, walk, clause).await?;
        stepped(adapter, walk, clause).await?;
    }
    let timers = timers_of(adapter, &[&waits, &other], kit.at(2, 120), clause).await?;
    let set = [&waits, &other]
        .into_iter()
        .flat_map(|walk| ["early", "late"].map(|node| walk.kept_timer(&walk.timer(node))));
    let mut expected: Vec<KeptTimer> = built(set.collect(), clause)?;
    expected.sort_by(|one, other| (one.at, &one.key.0).cmp(&(other.at, &other.key.0)));
    same(&timers.came, &expected, clause)
}

/// Holds three occurrences of two kinds recorded for a run of the suite's own document, and the first of a second run, to [`Clause::Numbers`].
async fn numbers<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    kit: &Kit,
) -> Result<(), Broken> {
    let clause = Clause::Numbers;
    let mut both = built(
        Walk::start(&kit.both, space, "numbers", kit.at(3, 0)),
        clause,
    )?;
    started(adapter, &both, clause).await?;
    stepped(adapter, &mut both, clause).await?;
    let refund = ("refund", &kit.no_worker);
    settles(adapter, &mut both, refund, kit.at(3, 1), clause).await?;
    fires(adapter, &mut both, "pause", kit.at(3, 30), clause).await?;
    let again = ("again", &kit.no_worker);
    settles(adapter, &mut both, again, kit.at(3, 31), clause).await?;
    holds(adapter, &both, clause).await?;

    let mut second = built(
        Walk::start(&kit.both, space, "numbers-2", kit.at(3, 0)),
        clause,
    )?;
    started(adapter, &second, clause).await?;
    stepped(adapter, &mut second, clause).await?;
    settles(adapter, &mut second, refund, kit.at(3, 1), clause).await?;
    holds(adapter, &second, clause).await
}

/// Holds a timer of two waits fired twice, a timer that was never set, the timers left, and a firing that names a second run's timer, to [`Clause::FiredOnce`].
async fn fired_once<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    kit: &Kit,
) -> Result<(), Broken> {
    let clause = Clause::FiredOnce;
    let mut walk = built(
        Walk::start(&kit.two_waits, space, "fired", kit.at(4, 0)),
        clause,
    )?;
    started(adapter, &walk, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    fires(adapter, &mut walk, "early", kit.at(4, 30), clause).await?;
    for key in [walk.timer("early"), unknown_timer()] {
        let answer = adapter.record_fired(space, &walk.run, &key, kit.at(4, 31));
        answers(answer.await, &Err(NotFired::NotSet), clause)?;
    }
    holds(adapter, &walk, clause).await?;
    let late = built(walk.kept_timer(&walk.timer("late")), clause)?;
    let came = timers_of(adapter, &[&walk], kit.at(4, 30), clause).await?;
    same(
        &came,
        &Timers {
            came: Vec::new(),
            next: Some(late.at),
        },
        clause,
    )?;
    let left = timers_of(adapter, &[&walk], late.at, clause).await?;
    same(&left.came, &vec![late.clone()], clause)?;

    let other = Walk::start(&kit.two_waits, space, "fired-other", kit.at(4, 0));
    let mut other = built(other, clause)?;
    started(adapter, &other, clause).await?;
    stepped(adapter, &mut other, clause).await?;
    let another_s = built(other.kept_timer(&other.timer("late")), clause)?;
    let fired = adapter.record_fired(space, &walk.run, &another_s.key, kit.at(4, 60));
    answers(fired.await, &Err(NotFired::NotSet), clause)?;
    holds(adapter, &walk, clause).await?;
    holds(adapter, &other, clause).await?;
    let early = built(other.kept_timer(&other.timer("early")), clause)?;
    let mut set = vec![early, late, another_s];
    set.sort_by(|one, other| (one.at, &one.key.0).cmp(&(other.at, &other.key.0)));
    let left = timers_of(adapter, &[&walk, &other], kit.at(4, 60), clause).await?;
    same(&left.came, &set, clause)
}
