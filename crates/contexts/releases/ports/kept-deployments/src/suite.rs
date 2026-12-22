// SPDX-License-Identifier: Apache-2.0
//! The suite that each adapter of the port passes: it reads back what it keeps as it was kept, numbers the deployments of a space from 1 with no gap, and keeps one only over the number that it was judged against.

use std::collections::BTreeSet;
use std::num::{NonZeroU8, NonZeroU32};

use access::Space;
use check::digest;
use deployments::Kept;
use graphs::{Digest, WorkflowName};
use releases::Workflow;
use serde_json::{Map, Value, json};

use crate::{Deployment, KeptDeployments, LiveKept, NotKept, Unavailable};

/// A clause of the port, in the order in which [`suite`] holds an adapter to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clause {
    /// A space in which nothing was kept has no deployment, no live revision, no workflow and no revision kept.
    Empty,
    /// The deployments of a space are numbered from 1 with no gap, one that changes nothing among them (deployments §7).
    Numbered,
    /// What is live is read back as it was kept, each text byte for byte, in the order of the workflows' names, compared byte by byte; a revision asked for by its workflow and its digest is read back so too, in no stated order.
    ReadBack,
    /// A deployment over a number that is not the space's last is not kept, and nothing of it is.
    Moved,
    /// A later deployment's revision is the live one of its workflow, and the one that it took the place of is kept still: a revision is never changed or dropped (deployments §1).
    Later,
    /// A revision kept before is made live again by a later deployment, and stays kept once.
    Again,
    /// A revision is found under its digest for its own workflow alone.
    OfItsWorkflow,
    /// What is kept in one space is not in another.
    Apart,
    /// The workflows of a space are answered in the order of their names, compared byte by byte, from the first name past the one given, whether or not it names a workflow, as many as asked at most.
    Workflows,
}

/// How an adapter breaks a clause of the port, in the state that [`suite`] arranged: what it returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Broken {
    /// It answered that it is unavailable, though what it keeps was arranged to answer.
    Unavailable(Clause),
    /// It answered otherwise than the clause says.
    Answered(Clause),
}

/// Holds an adapter to each clause of the port, in order, and returns how it breaks the first that it breaks, if it does.
///
/// The adapter is handed empty, and `space` and `other` are two spaces of it. The suite keeps four deployments in `space`, and reads `other` alone.
///
/// # Errors
///
/// Returns [`Broken`] at the first clause that the adapter breaks.
pub async fn suite(
    adapter: &impl KeptDeployments,
    space: &Space,
    other: &Space,
) -> Result<(), Broken> {
    let kept = Revisions::new();
    empty(adapter, space, &kept, Clause::Empty).await?;
    numbered(adapter, space, &kept).await?;
    moved(adapter, space, &kept).await?;
    later(adapter, space, &kept).await?;
    empty(adapter, other, &kept, Clause::Apart).await?;
    workflows(adapter, space, &kept).await
}

/// The revisions that the suite keeps.
struct Revisions {
    /// A revision of `orders` that names no kind.
    orders: Kept,
    /// A revision of `refunds` whose manifest's text is no JSON: what keeps it judges nothing.
    refunds: Kept,
    /// A later revision of `orders`, with a manifest.
    changed: Kept,
}

impl Revisions {
    /// Returns the three.
    fn new() -> Self {
        Self {
            orders: revision("orders", &json!(1), &[]),
            refunds: Kept {
                manifests: vec![ANY_TEXT.to_owned()],
                ..revision("refunds", &json!(1), &[pay()])
            },
            changed: revision("orders", &json!(2), &[pay()]),
        }
    }
}

/// A manifest's text that no parse takes.
const ANY_TEXT: &str = "{ \"manifest\": 1,\n  not JSON";

/// Holds that `space` is empty: no deployment, no live revision, no workflow, and none of the suite's revisions kept.
async fn empty(
    adapter: &impl KeptDeployments,
    space: &Space,
    kept: &Revisions,
    clause: Clause,
) -> Result<(), Broken> {
    let live = read(adapter.live(space).await, clause)?;
    let listed = read(adapter.workflows(space, None, NonZeroU8::MAX).await, clause)?;
    let found = read(
        (adapter.revisions(space, &asked(&[&kept.orders, &kept.refunds, &kept.changed]))).await,
        clause,
    )?;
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
    let first = adapter
        .keep(space, &over(0, &[&kept.refunds, &kept.orders]))
        .await;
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
            standing(Some(2), &[&kept.orders, &kept.refunds]),
            unordered(vec![kept.refunds.clone(), kept.orders.clone()]),
        ),
        Clause::ReadBack,
    )
}

/// Holds deployments over a number that is not the space's last to [`Clause::Moved`].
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
            standing(Some(2), &[&kept.orders, &kept.refunds]),
            Vec::new(),
        ),
        Clause::Moved,
    )
}

/// Holds a third deployment to [`Clause::Later`], a fourth to [`Clause::Again`], and what they keep to [`Clause::OfItsWorkflow`].
async fn later(
    adapter: &impl KeptDeployments,
    space: &Space,
    kept: &Revisions,
) -> Result<(), Broken> {
    let third = adapter.keep(space, &over(2, &[&kept.changed])).await;
    numbers(third, Ok(number(3)), Clause::Later)?;
    let live = read(adapter.live(space).await, Clause::Later)?;
    let both = asked(&[&kept.orders, &kept.changed]);
    let found = read(adapter.revisions(space, &both).await, Clause::Later)?;
    same(
        &(live, unordered(found)),
        &(
            standing(Some(3), &[&kept.changed, &kept.refunds]),
            unordered(vec![kept.orders.clone(), kept.changed.clone()]),
        ),
        Clause::Later,
    )?;

    let fourth = adapter.keep(space, &over(3, &[&kept.orders])).await;
    numbers(fourth, Ok(number(4)), Clause::Again)?;
    let live = read(adapter.live(space).await, Clause::Again)?;
    let found = read(adapter.revisions(space, &both).await, Clause::Again)?;
    same(
        &(live, unordered(found)),
        &(
            standing(Some(4), &[&kept.orders, &kept.refunds]),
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

/// Holds the lists of the space's workflows to [`Clause::Workflows`].
async fn workflows(
    adapter: &impl KeptDeployments,
    space: &Space,
    kept: &Revisions,
) -> Result<(), Broken> {
    let orders = Some(&kept.orders.workflow);
    let refunds = Some(&kept.refunds.workflow);
    let lists = [
        (None, NonZeroU8::MAX, vec![&kept.orders, &kept.refunds]),
        (None, NonZeroU8::MIN, vec![&kept.orders]),
        (orders, NonZeroU8::MAX, vec![&kept.refunds]),
        (refunds, NonZeroU8::MAX, Vec::new()),
    ];
    for (after, limit, expected) in lists {
        let listed = read(
            adapter.workflows(space, after, limit).await,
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

/// Returns what was read, or [`Broken::Unavailable`] at `clause`.
fn read<T>(answer: Result<T, Unavailable>, clause: Clause) -> Result<T, Broken> {
    answer.map_err(|Unavailable| Broken::Unavailable(clause))
}

/// Holds that a deployment was kept, or not, as `expected` says, at `clause`.
fn numbers(
    answer: Result<NonZeroU32, NotKept>,
    expected: Result<NonZeroU32, NotKept>,
    clause: Clause,
) -> Result<(), Broken> {
    match answer {
        Err(NotKept::Unavailable) => Err(Broken::Unavailable(clause)),
        Ok(_) | Err(NotKept::Moved) => same(&answer, &expected, clause),
    }
}

/// Returns `Ok(())` where the adapter answered `read` as the clause expects, or the clause broken.
fn same<T: PartialEq>(read: &T, expected: &T, clause: Clause) -> Result<(), Broken> {
    if read == expected {
        Ok(())
    } else {
        Err(Broken::Answered(clause))
    }
}

/// Returns the deployment number `number`, from 1.
fn number(number: u32) -> NonZeroU32 {
    NonZeroU32::MIN.saturating_add(number.saturating_sub(1))
}

/// Returns a deployment over the deployment numbered `after`, or over none where it is 0, that made `live` live.
fn over(after: u32, live: &[&Kept]) -> Deployment {
    Deployment {
        after: NonZeroU32::new(after),
        live: live.iter().map(|&kept| kept.clone()).collect(),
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

/// Returns the manifest of the effect `shop.pay@1`.
fn pay() -> Value {
    json!({
        "manifest": 1,
        "kind": "shop.pay",
        "version": "1",
        "shape": "effect",
        "description": "Pay an order.",
        "config": {"type": "object", "additionalProperties": false},
        "ports": {"main": {"schema": {"type": "object"}}}
    })
}

/// Returns the revision of the workflow `name` as it is kept: a document that makes `value`, and where `manifests` holds one, that names `shop.pay@1` after it; each text written across lines, as a person writes one; named by its digest (deployments §1).
fn revision(name: &str, value: &Value, manifests: &[Value]) -> Kept {
    let mut nodes = vec![
        json!({"id": "start", "kind": "on_start@1"}),
        json!({"id": "make", "kind": "transform@1", "with": {"value": value}}),
    ];
    let mut edges = vec![json!({"from": "start", "to": "make"})];
    let mut kinds = Map::new();
    for manifest in manifests {
        nodes.push(json!({"id": "pay", "kind": "shop.pay@1"}));
        edges.push(json!({"from": "make", "to": "pay"}));
        kinds.insert(
            "shop.pay@1".to_owned(),
            Value::String(digest(manifest).as_str().to_owned()),
        );
    }
    let document = json!({"kinegraph": 1, "name": name, "nodes": nodes, "edges": edges});
    let named = json!({"document": digest(&document).as_str(), "kinds": kinds});
    Kept {
        workflow: WorkflowName(name.to_owned()),
        digest: digest(&named),
        document: format!("{document:#}\n"),
        manifests: manifests
            .iter()
            .map(|manifest| format!("{manifest:#}\n"))
            .collect(),
    }
}
