// SPDX-License-Identifier: Apache-2.0
//! The start (machine §5.1): the first state of a run, from its `started`; and, in [`judging`], how a start is judged before it becomes one (starts §2).

use std::collections::{BTreeMap, BTreeSet};

use access::Space;
use check::{Graph, Shape};
use graphs::{Digest, Name};
use runs::{Edition, Firing, Instant, Reached, RunId, State, Status};
use serde_json::{Value, json};

use crate::{NoTrigger, NotApplied, ready, root_tag, triggered};

pub(crate) mod judging;

/// What a `started` carries, borrowed from it.
pub(crate) struct Started<'o> {
    /// The run's id.
    pub(crate) run: &'o RunId,
    /// The trigger that the run starts from.
    pub(crate) trigger: &'o Name,
    /// The event, as it was delivered, which the trigger emits on `main` with the instant at which it took it.
    pub(crate) event: &'o Value,
    /// The run's input.
    pub(crate) input: &'o Value,
    /// The run's space.
    pub(crate) space: &'o Space,
}

/// Returns the first state of the run that `started` starts at `now` over `graph`, of edition 1, pinning `revision`: the digest that names the revision that releases made of `graph` (deployments §1).
///
/// Every node of the root region that has a firing gets it under the root tag, by its shape: the trigger that the start names fires, succeeds and emits on `main` an object of two keys, `event`, the event as it was delivered, and `matched_at`, `now` as the instant at which it took it (document §5, machine §5.1), the other triggers settle as skipped (document §5), and every other is pending. Each settles before the run is quiet (foundations §2.2). Every node of this build is in the root region and has a firing; a shape that has none, as a receive has none (foundations §2.5), comes with its own arm here.
///
/// # Errors
///
/// Returns [`NotApplied::NotATrigger`] where the start names a node that is not one of the graph's triggers, as [`triggered`] decides it.
pub(crate) fn start(
    graph: &Graph,
    revision: &Digest,
    started: &Started<'_>,
    now: Instant,
) -> Result<State, NotApplied> {
    match triggered(graph, Some(started.trigger)) {
        Ok(_) => {}
        // `NoneOfSeveral` answers only a start that names no trigger, and a `started` always names one, so only `NotOfTheGraph` comes here.
        Err(NoTrigger::NotOfTheGraph | NoTrigger::NoneOfSeveral) => {
            return Err(NotApplied::NotATrigger {
                node: started.trigger.clone(),
            });
        }
    }
    let root = root_tag();
    let matched = Firing {
        node: started.trigger.clone(),
        tag: root.clone(),
    };
    let payload = json!({"event": started.event, "matched_at": now});
    let (succeeded, token) = ready::succeeded_on_main(&matched, payload);
    let firings: BTreeMap<Firing, Reached> = graph
        .nodes()
        .iter()
        .map(|node| {
            let reached = match node.shape() {
                Shape::Trigger(_) if node.id() == started.trigger => succeeded.clone(),
                Shape::Trigger(_) => Reached::Skipped,
                Shape::Transform(_) | Shape::Choice(_) | Shape::Wait(_) | Shape::Effect(_) => {
                    Reached::Pending
                }
            };
            (
                Firing {
                    node: node.id().clone(),
                    tag: root.clone(),
                },
                reached,
            )
        })
        .collect();
    Ok(State {
        edition: Edition::One,
        revision: revision.clone(),
        run: started.run.clone(),
        space: started.space.clone(),
        started_at: now,
        trigger: started.trigger.clone(),
        input: started.input.clone(),
        firings,
        tokens: vec![token],
        taken: BTreeSet::new(),
        jobs: BTreeMap::new(),
        timers: BTreeMap::new(),
        status: Status::Running,
    })
}
