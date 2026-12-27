// SPDX-License-Identifier: Apache-2.0
//! The suite that each adapter of the port passes: it reads back what it keeps as it was kept, numbers the deployments of each space from 1 with no gap, keeps one only over the number that it was judged against, orders names by their bytes, retires what a deployment retires, and reads each deployment back whole by its number.

mod revisions;

use std::collections::{BTreeMap, BTreeSet};
use std::num::{NonZeroU8, NonZeroU32};

use access::Space;
use deployments::Kept;
use graphs::{Digest, Instant, WorkflowName};
use releases::{Change, Labels, Workflow};
use serde_json::{Map, Value, json};

use self::revisions::Revisions;
use crate::{Deployment, KeptDeployments, LiveKept, NotKept, NotRead};

/// A clause of the port, in the order in which [`suite`] holds an adapter to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clause {
    /// A space in which nothing was kept has no deployment, no live revision, no workflow and no revision kept.
    Empty,
    /// The deployments of a space are numbered from 1 with no gap, one that changes nothing among them (deployments §7).
    Numbered,
    /// What is live is read back as it was kept, each text byte for byte, in the order of the workflows' names, compared byte by byte; a revision asked for by its workflow and its digest is read back so too, in no stated order.
    ReadBack,
    /// A deployment over a number that is not the space's last, below it or above it, is not kept, and nothing of it is.
    Moved,
    /// A later deployment's revision is the live one of its workflow, and the one that it took the place of is kept still: a revision is never dropped (deployments §1).
    Later,
    /// A revision kept before, made live again by a later deployment that gives it with other texts of the same digest, stays kept once, with the texts that it was first kept with: a revision is never changed (deployments §1, §5).
    Again,
    /// A revision is found under its digest for its own workflow alone.
    OfItsWorkflow,
    /// What is kept in one space is not in another.
    Apart,
    /// Each space numbers its own deployments from 1, and keeping one in a space leaves every other as it was.
    EachSpace,
    /// The workflows of a space are answered in the order of their names, compared byte by byte, from the first name past the one given, whether or not it names a workflow, as many as asked at most.
    Workflows,
    /// The live revision of one workflow is answered by its digest, the one that `live` and `workflows` give for it, whichever of its revisions kept is live; none where the space has no live revision of the workflow, as of a name that begins the names of two of its workflows, or of one live in another space alone.
    LiveOf,
    /// A workflow of a `retired` change has no live revision after the deployment: `live` and `live_of` give none of it, `workflows` lists it with none, and its revisions stay kept (deployments §1, §5).
    Retired,
    /// Each deployment is read back by its number as it was kept: who made it and when, whether it pruned, its labels, its evidence, an empty object among them, and its changes; and none for a number that names no deployment of the space (deployments §5).
    Whole,
}

/// Why [`suite`] does not pass: how an adapter breaks a clause of the port, in the state that the suite arranged; or, at a clause whose workflows' names the suite makes, that a text of its own is no workflow's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Broken {
    /// It answered that it is unavailable, though what it keeps was arranged to answer.
    Unavailable(Clause),
    /// It answered that what it keeps cannot be read, though the suite kept only what can be.
    Unreadable(Clause),
    /// What it gave is not equal to what the clause says, each text byte for byte; or a text of the suite's own is no workflow's name, which the suite finds before it asks the adapter anything by that text.
    Unequal(Clause),
}

/// Holds an adapter to each clause of the port, in order, and returns why it does not pass at the first clause where it does not: how the adapter breaks it, or that the suite cannot make a workflow's name of its own there.
///
/// The adapter is handed empty, and `space` and `other` are two spaces of it. The suite keeps four deployments in `space`, then one in `other`, and then a fifth in `space`, which retires a workflow.
///
/// # Errors
///
/// Returns [`Broken`] at the first clause that the adapter breaks, or at the first whose workflows' names the suite cannot make. The suite makes its own workflows' names from texts by [`WorkflowName::written`]: were one of those texts no workflow's name, it would return [`Broken::Unequal`] at the first clause that holds the name.
pub async fn suite(
    adapter: &impl KeptDeployments,
    space: &Space,
    other: &Space,
) -> Result<(), Broken> {
    let Some(kept) = Revisions::new() else {
        return Err(Broken::Unequal(Clause::Empty));
    };
    empty(adapter, space, &kept, Clause::Empty).await?;
    numbered(adapter, space, &kept).await?;
    moved(adapter, space, &kept).await?;
    let changed = later(adapter, space, &kept).await?;
    again(adapter, space, &kept).await?;
    empty(adapter, other, &kept, Clause::Apart).await?;
    each_space(adapter, space, other, &kept).await?;
    workflows(adapter, space, &kept).await?;
    live_of(adapter, space, other, &kept, changed).await?;
    retired(adapter, space, &kept).await?;
    whole(adapter, space, other, &kept).await
}

/// What the suite reads of `space` while the later revision of `orders` is live, which is not the first revision of it kept: what `live` gave, with what `workflows` and `live_of` of `orders` answered, held to [`Clause::LiveOf`] once the clauses before it pass.
struct Changed {
    /// What `live` gave, which [`Clause::Later`] holds.
    live: LiveKept,
    /// What `workflows` answered, from the first name, as many as can be asked.
    listed: Result<Vec<Workflow>, NotRead>,
    /// What `live_of` answered of `orders`.
    live_of: Result<Option<Digest>, NotRead>,
}

/// Holds that `space` is empty: no deployment, no live revision, no workflow, and none of the suite's revisions kept.
async fn empty(
    adapter: &impl KeptDeployments,
    space: &Space,
    kept: &Revisions,
    clause: Clause,
) -> Result<(), Broken> {
    let live = read(adapter.live(space).await, clause)?;
    let listed = read(adapter.workflows(space, None, NonZeroU8::MAX).await, clause)?;
    let every = [&kept.orders, &kept.rerun, &kept.refunds, &kept.changed];
    let found = read(adapter.revisions(space, &asked(&every)).await, clause)?;
    same(
        &(live, listed, found),
        &(standing(None, &[]), Vec::new(), Vec::new()),
        clause,
    )
}

/// Holds the first two deployments to [`Clause::Numbered`], and what they leave to [`Clause::ReadBack`].
async fn numbered(
    adapter: &impl KeptDeployments,
    space: &Space,
    kept: &Revisions,
) -> Result<(), Broken> {
    let made = [&kept.refunds, &kept.orders, &kept.rerun];
    let first = adapter.keep(space, &over(0, &made)).await;
    numbers(first, Ok(number(1)), Clause::Numbered)?;
    let second = adapter.keep(space, &over(1, &[])).await;
    numbers(second, Ok(number(2)), Clause::Numbered)?;

    let live = read(adapter.live(space).await, Clause::ReadBack)?;
    let found = read(
        (adapter.revisions(space, &asked(&[&kept.refunds, &kept.orders]))).await,
        Clause::ReadBack,
    )?;
    same(
        &(live, unordered(found)),
        &(
            standing(Some(2), &[&kept.orders, &kept.rerun, &kept.refunds]),
            unordered(vec![kept.refunds.clone(), kept.orders.clone()]),
        ),
        Clause::ReadBack,
    )
}

/// Holds deployments over a number that is not the space's last, below it, none, and above it, to [`Clause::Moved`].
async fn moved(
    adapter: &impl KeptDeployments,
    space: &Space,
    kept: &Revisions,
) -> Result<(), Broken> {
    for after in [0, 1, 3] {
        let stale = adapter.keep(space, &over(after, &[&kept.changed])).await;
        numbers(stale, Err(NotKept::Moved), Clause::Moved)?;
    }
    let live = read(adapter.live(space).await, Clause::Moved)?;
    let found = read(
        adapter.revisions(space, &asked(&[&kept.changed])).await,
        Clause::Moved,
    )?;
    same(
        &(live, found),
        &(
            standing(Some(2), &[&kept.orders, &kept.rerun, &kept.refunds]),
            Vec::new(),
        ),
        Clause::Moved,
    )
}

/// Holds a third deployment to [`Clause::Later`], and returns what [`Clause::LiveOf`] asks of the state that it leaves.
async fn later(
    adapter: &impl KeptDeployments,
    space: &Space,
    kept: &Revisions,
) -> Result<Changed, Broken> {
    let third = adapter.keep(space, &over(2, &[&kept.changed])).await;
    numbers(third, Ok(number(3)), Clause::Later)?;
    let live = read(adapter.live(space).await, Clause::Later)?;
    let both = asked(&[&kept.orders, &kept.changed]);
    let found = read(adapter.revisions(space, &both).await, Clause::Later)?;
    let found = unordered(found);
    same(
        &(&live, &found),
        &(
            &standing(Some(3), &[&kept.changed, &kept.rerun, &kept.refunds]),
            &unordered(vec![kept.orders.clone(), kept.changed.clone()]),
        ),
        Clause::Later,
    )?;
    Ok(Changed {
        live,
        listed: adapter.workflows(space, None, NonZeroU8::MAX).await,
        live_of: adapter.live_of(space, &kept.orders.workflow).await,
    })
}

/// Holds a fourth deployment, which makes the first revision of `orders` live again written another way, to [`Clause::Again`], and what the four keep to [`Clause::OfItsWorkflow`].
async fn again(
    adapter: &impl KeptDeployments,
    space: &Space,
    kept: &Revisions,
) -> Result<(), Broken> {
    let fourth = adapter.keep(space, &over(3, &[&kept.orders_again])).await;
    numbers(fourth, Ok(number(4)), Clause::Again)?;
    let live = read(adapter.live(space).await, Clause::Again)?;
    let both = asked(&[&kept.orders, &kept.changed]);
    let found = read(adapter.revisions(space, &both).await, Clause::Again)?;
    same(
        &(live, unordered(found)),
        &(
            standing(Some(4), &[&kept.orders, &kept.rerun, &kept.refunds]),
            unordered(vec![kept.orders.clone(), kept.changed.clone()]),
        ),
        Clause::Again,
    )?;

    let elsewhere = BTreeSet::from([(kept.refunds.workflow.clone(), kept.orders.digest.clone())]);
    let found = read(
        adapter.revisions(space, &elsewhere).await,
        Clause::OfItsWorkflow,
    )?;
    same(&found, &Vec::new(), Clause::OfItsWorkflow)
}

/// Holds a first deployment in `other`, after the four of `space`, to [`Clause::EachSpace`].
async fn each_space(
    adapter: &impl KeptDeployments,
    space: &Space,
    other: &Space,
    kept: &Revisions,
) -> Result<(), Broken> {
    let first = adapter.keep(other, &over(0, &[&kept.changed])).await;
    numbers(first, Ok(number(1)), Clause::EachSpace)?;
    let there = read(adapter.live(other).await, Clause::EachSpace)?;
    let here = read(adapter.live(space).await, Clause::EachSpace)?;
    same(
        &(there, here),
        &(
            standing(Some(1), &[&kept.changed]),
            standing(Some(4), &[&kept.orders, &kept.rerun, &kept.refunds]),
        ),
        Clause::EachSpace,
    )
}

/// Holds the lists of the space's workflows to [`Clause::Workflows`]: whole, in pages, and from names that name no workflow.
async fn workflows(
    adapter: &impl KeptDeployments,
    space: &Space,
    kept: &Revisions,
) -> Result<(), Broken> {
    let all = [&kept.orders, &kept.rerun, &kept.refunds];
    let lists = [
        (None, NonZeroU8::MAX, all.to_vec()),
        (None, NonZeroU8::MIN, vec![&kept.orders]),
        (Some("orders"), NonZeroU8::MIN, vec![&kept.rerun]),
        (Some("re-run"), NonZeroU8::MAX, vec![&kept.refunds]),
        (Some("refunds"), NonZeroU8::MAX, Vec::new()),
        (Some("re"), NonZeroU8::MAX, vec![&kept.rerun, &kept.refunds]),
        (Some("re-s"), NonZeroU8::MAX, vec![&kept.refunds]),
    ];
    for (after, limit, expected) in lists {
        let after = (after.map(WorkflowName::written))
            .map(|name| name.ok_or(Broken::Unequal(Clause::Workflows)))
            .transpose()?;
        let listed = read(
            adapter.workflows(space, after.as_ref(), limit).await,
            Clause::Workflows,
        )?;
        same(
            &listed,
            &expected.into_iter().map(workflow).collect(),
            Clause::Workflows,
        )?;
    }
    Ok(())
}

/// Holds the live revision of each workflow to [`Clause::LiveOf`]: in `space`, that of `orders` while its later revision was live, beside what `live` and `workflows` gave then; that of each of its three workflows now, when the first revision of `orders` is live again and is not the last of it kept, beside what `live` and `workflows` give; and none of `re`, which begins `re-run` and `refunds`, nor of `returns`, never deployed; in `other`, the later revision of `orders` live there, and none of `refunds`, live in `space` alone.
async fn live_of(
    adapter: &impl KeptDeployments,
    space: &Space,
    other: &Space,
    kept: &Revisions,
    changed: Changed,
) -> Result<(), Broken> {
    let clause = Clause::LiveOf;
    let orders = &kept.orders.workflow;
    let answered = read(changed.live_of, clause)?;
    let listed = read(changed.listed, clause)?;
    let of_live = (changed.live.revisions.iter())
        .find(|revision| revision.workflow == *orders)
        .map(|revision| revision.digest.clone());
    let of_listed = (listed.into_iter())
        .find(|workflow| workflow.name == *orders)
        .and_then(|workflow| workflow.revision);
    let then = Some(kept.changed.digest.clone());
    same(
        &(answered, of_live, of_listed),
        &(then.clone(), then.clone(), then),
        clause,
    )?;

    let live = read(adapter.live(space).await, clause)?;
    let listed = read(adapter.workflows(space, None, NonZeroU8::MAX).await, clause)?;
    let mut answered = Vec::new();
    for revision in [&kept.orders, &kept.rerun, &kept.refunds] {
        answered.push(read(
            adapter.live_of(space, &revision.workflow).await,
            clause,
        )?);
    }
    let expected = vec![
        Some(kept.orders.digest.clone()),
        Some(kept.rerun.digest.clone()),
        Some(kept.refunds.digest.clone()),
    ];
    let of_live = (live.revisions.iter()).map(|revision| Some(revision.digest.clone()));
    let of_listed = listed.into_iter().map(|workflow| workflow.revision);
    same(
        &(&answered, &of_live.collect(), &of_listed.collect()),
        &(&expected, &expected, &expected),
        clause,
    )?;

    let mut elsewhere = Vec::new();
    for (in_space, name) in [
        (space, "re"),
        (space, "returns"),
        (other, "orders"),
        (other, "refunds"),
    ] {
        let name = WorkflowName::written(name).ok_or(Broken::Unequal(clause))?;
        elsewhere.push(read(adapter.live_of(in_space, &name).await, clause)?);
    }
    same(
        &elsewhere,
        &vec![None, None, Some(kept.changed.digest.clone()), None],
        clause,
    )
}

/// Holds a fifth deployment in `space`, which prunes and retires `re-run`, to [`Clause::Retired`].
async fn retired(
    adapter: &impl KeptDeployments,
    space: &Space,
    kept: &Revisions,
) -> Result<(), Broken> {
    let clause = Clause::Retired;
    let fifth = adapter.keep(space, &retiring(kept)).await;
    numbers(fifth, Ok(number(5)), clause)?;
    let live = read(adapter.live(space).await, clause)?;
    let of_rerun = read(adapter.live_of(space, &kept.rerun.workflow).await, clause)?;
    let listed = read(adapter.workflows(space, None, NonZeroU8::MAX).await, clause)?;
    let found = read(
        adapter.revisions(space, &asked(&[&kept.rerun])).await,
        clause,
    )?;
    same(
        &(live, of_rerun, listed, found),
        &(
            standing(Some(5), &[&kept.orders, &kept.refunds]),
            None,
            vec![
                workflow(&kept.orders),
                Workflow {
                    name: kept.rerun.workflow.clone(),
                    revision: None,
                },
                workflow(&kept.refunds),
            ],
            vec![kept.rerun.clone()],
        ),
        clause,
    )
}

/// Holds each deployment that the suite kept to [`Clause::Whole`]: the five of `space` and the one of `other`, each read back by its number, and none past the last of each space.
async fn whole(
    adapter: &impl KeptDeployments,
    space: &Space,
    other: &Space,
    kept: &Revisions,
) -> Result<(), Broken> {
    let clause = Clause::Whole;
    let mut read_back = Vec::new();
    let mut expected = Vec::new();
    for (in_space, at, deployment) in kept_by_the_suite(space, other, kept) {
        read_back.push(read(
            adapter.deployment(in_space, number(at)).await,
            clause,
        )?);
        expected.push(Some(whole_of(&deployment, number(at))));
    }
    for (in_space, past) in [(space, 6), (other, 2)] {
        read_back.push(read(
            adapter.deployment(in_space, number(past)).await,
            clause,
        )?);
        expected.push(None);
    }
    same(&read_back, &expected, clause)
}

/// Returns each deployment that the suite keeps, with its space and its number, in the order kept.
fn kept_by_the_suite<'s>(
    space: &'s Space,
    other: &'s Space,
    kept: &Revisions,
) -> Vec<(&'s Space, u32, Deployment)> {
    vec![
        (
            space,
            1,
            over(0, &[&kept.refunds, &kept.orders, &kept.rerun]),
        ),
        (space, 2, over(1, &[])),
        (space, 3, over(2, &[&kept.changed])),
        (space, 4, over(3, &[&kept.orders_again])),
        (other, 1, over(0, &[&kept.changed])),
        (space, 5, retiring(kept)),
    ]
}

/// Returns `deployment` as it is read back under `number`.
fn whole_of(deployment: &Deployment, number: NonZeroU32) -> releases::Deployment {
    releases::Deployment {
        number,
        made_by: deployment.made_by.clone(),
        made_at: deployment.made_at,
        prune: deployment.prune,
        labels: deployment.labels.clone(),
        evidence: deployment.evidence.clone(),
        changes: deployment.changes.clone(),
    }
}

/// Returns what was read, or how it was not read, as [`Broken::Unavailable`] or [`Broken::Unreadable`] at `clause`.
fn read<T>(answer: Result<T, NotRead>, clause: Clause) -> Result<T, Broken> {
    answer.map_err(|not_read| match not_read {
        NotRead::Unavailable => Broken::Unavailable(clause),
        NotRead::Unreadable => Broken::Unreadable(clause),
    })
}

/// Holds that a deployment was kept, or not, as `expected` says, at `clause`.
fn numbers(
    answer: Result<NonZeroU32, NotKept>,
    expected: Result<NonZeroU32, NotKept>,
    clause: Clause,
) -> Result<(), Broken> {
    match answer {
        Err(NotKept::Unavailable) => Err(Broken::Unavailable(clause)),
        Err(NotKept::Unreadable) => Err(Broken::Unreadable(clause)),
        Ok(_) | Err(NotKept::Moved) => same(&answer, &expected, clause),
    }
}

/// Returns `Ok(())` where the adapter answered `read` as the clause expects, or the clause broken.
fn same<T: PartialEq>(read: &T, expected: &T, clause: Clause) -> Result<(), Broken> {
    if read == expected {
        Ok(())
    } else {
        Err(Broken::Unequal(clause))
    }
}

/// Returns the deployment number `number`, from 1.
fn number(number: u32) -> NonZeroU32 {
    NonZeroU32::MIN.saturating_add(number.saturating_sub(1))
}

/// Returns a deployment over the deployment numbered `after`, or over none where it is 0, that made `live` live, each revision as a change of its workflow, the changes in the order of their workflows' names, as a deployment makes them, and that did not prune.
///
/// Each is made by its own principal, at its own instant, a millisecond and `after` seconds past one instant. The first is given a label and evidence that holds a text past ASCII, one past the basic plane, a number with a fraction and an object in a list; the second is given evidence of no member; the others are given neither.
fn over(after: u32, live: &[&Kept]) -> Deployment {
    let (labels, evidence) = match after {
        0 => (
            ("commit".parse().ok())
                .and_then(|name| Labels::new(BTreeMap::from([(name, "4fc4313".to_owned())])))
                .unwrap_or_default(),
            object(
                json!({"note": "é 𝄞", "scenarios": [{"name": "refund", "passed": true, "seconds": 0.25}]}),
            ),
        ),
        1 => (Labels::default(), Some(Map::new())),
        _ => (Labels::default(), None),
    };
    Deployment {
        after: NonZeroU32::new(after),
        made_by: format!("listed:deployer-{after}"),
        made_at: made_at(after),
        prune: false,
        labels,
        evidence,
        live: live.iter().map(|&kept| kept.clone()).collect(),
        changes: (live.iter())
            .map(|kept| (kept.workflow.as_str(), kept))
            .collect::<BTreeMap<_, _>>()
            .into_values()
            .map(|kept| Change::Added {
                workflow: kept.workflow.clone(),
                revision: kept.digest.clone(),
            })
            .collect(),
    }
}

/// Returns the fifth deployment of the space, over the fourth, which prunes and retires `re-run`, and makes nothing live.
fn retiring(kept: &Revisions) -> Deployment {
    Deployment {
        prune: true,
        changes: vec![Change::Retired {
            workflow: kept.rerun.workflow.clone(),
        }],
        ..over(4, &[])
    }
}

/// Returns the instant at which the deployment over `after` was made: a millisecond and `after` seconds past one instant.
fn made_at(after: u32) -> Instant {
    let first: Option<Instant> = "2026-12-27T09:30:00.001Z".parse().ok();
    first.map_or_else(
        || Instant::of(std::time::UNIX_EPOCH),
        |first| first.later_by(std::time::Duration::from_secs(u64::from(after))),
    )
}

/// Returns `value` as an object, or none where it is no object.
fn object(value: Value) -> Option<Map<String, Value>> {
    match value {
        Value::Object(object) => Some(object),
        _ => None,
    }
}

/// Returns what is live after the deployment numbered `last`, with `revisions` live, in the order given.
fn standing(last: Option<u32>, revisions: &[&Kept]) -> LiveKept {
    LiveKept {
        last: last.and_then(NonZeroU32::new),
        revisions: revisions.iter().map(|&kept| kept.clone()).collect(),
    }
}

/// Returns what asks for each of `revisions` by its workflow and its digest.
fn asked(revisions: &[&Kept]) -> BTreeSet<(WorkflowName, Digest)> {
    (revisions.iter())
        .map(|kept| (kept.workflow.clone(), kept.digest.clone()))
        .collect()
}

/// Returns `revisions` in an order of the suite's own, by workflow and digest and then texts, so that two answers that hold the same revisions, as often each, compare equal whatever order each was answered in.
fn unordered(mut revisions: Vec<Kept>) -> Vec<Kept> {
    revisions.sort_by(|one, other| {
        (&one.workflow, &one.digest, &one.document, &one.manifests).cmp(&(
            &other.workflow,
            &other.digest,
            &other.document,
            &other.manifests,
        ))
    });
    revisions
}

/// Returns the workflow of `kept`, as `workflows` lists it while `kept` is live.
fn workflow(kept: &Kept) -> Workflow {
    Workflow {
        name: kept.workflow.clone(),
        revision: Some(kept.digest.clone()),
    }
}
