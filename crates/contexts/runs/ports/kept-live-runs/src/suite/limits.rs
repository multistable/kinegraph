// SPDX-License-Identifier: Apache-2.0
//! The clause of the limits' read: which attempts passed their first limit, which limit that is, in which order, in every space, and when the next comes.

use access::Space;
use kept_runs::KeptRuns;
use runs::Instant;

use super::held::{answers, built, read, same};
use super::{Broken, Clause, settles, started, stepped};
use crate::walking::{Kit, Walk};
use crate::{KeptLimit, KeptLiveRuns, Limit, Limits};

/// Holds the limits' read to [`Clause::Limits`], over five runs of the suite's own document, three in one space and two of the same ids in the other, and one run of the thin workflow that a write ended.
///
/// The run whose id sorts after the other's in the first space, and the one of its id in the other space, start at the clause's first instant, and the run whose id sorts first a second later, so the order of the limits' instants and that of the keys differ. A run whose id sorts after both, in each space, starts at the first instant too, and its attempts only wait: so at one instant the waits of two runs' attempts of one space differ by key alone, and in whichever order the two spaces sort, two attempts differ by key and by space in opposite orders. Each attempt waits at first, `refund` for 60 seconds and `again` for 300. The later run's two attempts are handed out to the worker as they are ready, so that `refund` passes its deadline first and `again` its 90 seconds; the earlier run's `again` is handed out to no worker, so that it passes its deadline alone, 300 seconds on; and the earlier run's `refund`, waiting, is then ended by the engine. The thin run's attempt waits as a write ends its run.
pub(super) async fn limits<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    other: &Space,
    kit: &Kit,
) -> Result<(), Broken> {
    let clause = Clause::Limits;
    let (first, second) = (kit.at(14, 0), kit.at(14, 1));
    let mut earlier = built(Walk::start(&kit.both, space, "limits-b", first), clause)?;
    let mut later = built(Walk::start(&kit.both, space, "limits-a", second), clause)?;
    let mut there = built(Walk::start(&kit.both, other, "limits-b", first), clause)?;
    let mut last = built(Walk::start(&kit.both, space, "limits-d", first), clause)?;
    let mut last_there = built(Walk::start(&kit.both, other, "limits-d", first), clause)?;
    let mut thin = built(Walk::start(&kit.thin, space, "limits-c", first), clause)?;
    for walk in [
        &mut earlier,
        &mut later,
        &mut there,
        &mut last,
        &mut last_there,
        &mut thin,
    ] {
        started(adapter, walk, clause).await?;
        stepped(adapter, walk, clause).await?;
    }
    ended_by_a_write(adapter, &thin, clause).await?;
    let worker = Some(&kit.worker);
    for node in ["refund", "again"] {
        let (hand_out, record) = built(later.hand_out(node, worker, second), clause)?;
        answers(adapter.hand_out(space, &hand_out).await, &Ok(()), clause)?;
        later.handed_out(record);
    }
    let (hand_out, record) = built(earlier.hand_out("again", None, first), clause)?;
    answers(adapter.hand_out(space, &hand_out).await, &Ok(()), clause)?;
    earlier.handed_out(record);

    let walks = [&earlier, &later, &there, &last, &last_there, &thin];
    let at = |seconds| kit.at(14, seconds);
    let none_yet = limits_of(adapter, &walks, at(59), clause).await?;
    let none = Limits {
        passed: Vec::new(),
        next: Some(at(60)),
    };
    same(&none_yet, &none, clause)?;
    let waited = [
        earlier.kept_limit("refund", Limit::Wait, at(60)),
        there.kept_limit("refund", Limit::Wait, at(60)),
        last.kept_limit("refund", Limit::Wait, at(60)),
        last_there.kept_limit("refund", Limit::Wait, at(60)),
    ];
    let waited = Limits {
        passed: in_order(built(waited.into_iter().collect(), clause)?),
        next: Some(at(61)),
    };
    same(
        &limits_of(adapter, &walks, at(60), clause).await?,
        &waited,
        clause,
    )?;
    let no_worker = ("refund", &kit.no_worker);
    settles(adapter, &mut earlier, no_worker, at(60), clause).await?;

    let passed = [
        there.kept_limit("refund", Limit::Wait, at(60)),
        last.kept_limit("refund", Limit::Wait, at(60)),
        last_there.kept_limit("refund", Limit::Wait, at(60)),
        later.kept_limit("refund", Limit::Deadline, at(61)),
        later.kept_limit("again", Limit::Lost, at(91)),
        earlier.kept_limit("again", Limit::Deadline, at(300)),
        there.kept_limit("again", Limit::Wait, at(300)),
        last.kept_limit("again", Limit::Wait, at(300)),
        last_there.kept_limit("again", Limit::Wait, at(300)),
    ];
    let passed = Limits {
        passed: in_order(built(passed.into_iter().collect(), clause)?),
        next: None,
    };
    let walks = [&earlier, &later, &there, &last, &last_there, &thin];
    same(
        &limits_of(adapter, &walks, at(400), clause).await?,
        &passed,
        clause,
    )
}

/// Ends `walk`'s run, with its attempt waiting, by a write of the port that keeps the runs.
pub(super) async fn ended_by_a_write<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    walk: &Walk<'_>,
    clause: Clause,
) -> Result<(), Broken> {
    let mut end = built(walk.past(), clause)?;
    end.ends = true;
    answers(
        adapter.write(&walk.space, &walk.run, &end).await,
        &Ok(()),
        clause,
    )
}

/// Returns the attempts whose first limit passed at or before `until`, of the runs of `walks` alone, each in its space, in the order given, and the next limit's instant.
pub(super) async fn limits_of(
    adapter: &impl KeptLiveRuns,
    walks: &[&Walk<'_>],
    until: Instant,
    clause: Clause,
) -> Result<Limits, Broken> {
    let limits = read(adapter.limits(until).await, clause)?;
    let of_walks = |limit: &KeptLimit| {
        let of = |walk: &&Walk<'_>| walk.space == limit.space && walk.run == limit.run;
        walks.iter().any(of)
    };
    Ok(Limits {
        passed: limits.passed.into_iter().filter(of_walks).collect(),
        next: limits.next,
    })
}

/// Returns `limits` in the read's order: by their instants, then their keys, then their spaces.
pub(super) fn in_order(mut limits: Vec<KeptLimit>) -> Vec<KeptLimit> {
    limits.sort_by(|one, other| {
        (one.first.at, &one.key.0, &one.space).cmp(&(other.first.at, &other.key.0, &other.space))
    });
    limits
}
