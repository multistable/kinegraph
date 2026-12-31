// SPDX-License-Identifier: Apache-2.0
//! The start (machine §5.1): the first state of a run, from its `started`; and, in [`judging`], how a start is judged before it becomes one (starts §2).

use std::collections::{BTreeMap, BTreeSet};

use check::{Graph, Shape};
use graphs::Digest;
use runs::{Edition, Firing, Instant, Reached, Started, State, Status};
use serde_json::json;

use crate::{NoTrigger, NotApplied, ready, root_tag, triggered};

pub(crate) mod judging;

/// Returns the first state of the run that `started` starts at `now` over `graph`, of edition 1, pinning `revision`: the digest that names the revision that releases made of `graph` (deployments §1).
///
/// Every node of the root region that has a firing gets it under the root tag, by its shape: the trigger that the start names fires, succeeds and emits on `main` an object of two keys, `event`, the event as it was delivered, and `matched_at`, `now` as the instant at which it took it (document §5, machine §5.1), the other triggers settle as skipped (document §5), and every other is pending. Each settles before the run is quiet (foundations §2.2). A receive has no firing (foundations §2.5), and gets none. A graph that holds one starts no run, as [`carried_out`](crate::not_applied::carried_out) says, so every node of a graph that comes here is in the root region.
///
/// # Errors
///
/// Returns [`NotApplied::NotATrigger`] where the start names a node that is not one of the graph's triggers, as [`triggered`] decides it.
pub(crate) fn start(
    graph: &Graph,
    revision: &Digest,
    started: &Started,
    now: Instant,
) -> Result<State, NotApplied> {
    match triggered(graph, Some(&started.trigger)) {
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
        .filter_map(|node| {
            let reached = match node.shape() {
                Shape::Trigger(_) if *node.id() == started.trigger => succeeded.clone(),
                Shape::Trigger(_) => Reached::Skipped,
                Shape::Transform(_)
                | Shape::Choice(_)
                | Shape::Wait(_)
                | Shape::Effect(_)
                | Shape::Mounted(_) => Reached::Pending,
                Shape::Receive(_) => return None,
            };
            let firing = Firing {
                node: node.id().clone(),
                tag: root.clone(),
            };
            Some((firing, reached))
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

#[cfg(test)]
mod tests {
    use graphs::{Digest, Name};
    use runs::{Reached, RunId, Started};
    use serde_json::json;

    use super::start;

    /// A receive has no firing, so a run's first state holds none of it, beside the firing of each node of the root region that has one (foundations §2.5, machine §5.1). A start of a graph with a receive is refused before its state is made, so no occurrence brings one here, and the state is made in its place.
    ///
    /// Scenario: the first state is made of a run of a document of a start, a transform `sent` after it, and a receive `asked`, which no edge leaves.
    ///
    /// Expected behavior:
    /// - the state holds a firing of the start, which has succeeded, and one of `sent`, which is pending, and no other.
    #[test]
    fn a_receive_gets_no_firing_in_a_run_s_first_state() {
        let document = json!({
            "kinegraph": 1,
            "name": "nudged",
            "nodes": [
                {"id": "start", "kind": "on_start@1"},
                {"id": "sent", "kind": "transform@1", "with": {"value": 1}},
                {"id": "asked", "kind": "receive@1", "with": {"name": "nudge"}}
            ],
            "edges": [{"from": "start", "to": "sent"}]
        });
        let parsed = check::parse(&document.to_string(), None).unwrap();
        let graph = check::check(&parsed, &check::LockFile::empty()).unwrap();
        let revision: Digest = format!("sha256:{}", "a".repeat(64)).parse().unwrap();
        let started = Started {
            run: RunId("r1".to_owned()),
            trigger: Name("start".to_owned()),
            event: json!({}),
            input: json!({}),
            space: "shop".parse().unwrap(),
        };
        let now = "2026-12-21T09:30:00Z".parse().unwrap();

        let state = start(&graph, &revision, &started, now).unwrap();

        let firings: Vec<(&str, &Reached)> = (state.firings.iter())
            .map(|(firing, reached)| (firing.node.0.as_str(), reached))
            .collect();
        let succeeded = Reached::Succeeded {
            ports: [Name::main()].into(),
        };
        assert_eq!(
            firings,
            [("sent", &Reached::Pending), ("start", &succeeded)]
        );
    }
}
