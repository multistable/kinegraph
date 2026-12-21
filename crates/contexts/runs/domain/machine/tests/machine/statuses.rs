// SPDX-License-Identifier: Apache-2.0
//! How a quiet run ends, against foundations §2.3's list and errors §3.3, over states built by hand as a step hands them to `ending`: after it has fired all that is ready, and before the end settles what is left.

use std::num::NonZeroU32;

use graphs::{EngineErrorType, Name};
use kinegraph_machine::{ending, root_tag};
use runs::{Ended, Firing, JobKey, OpenJob, OpenTimer, Reached, State, TimerKey, TimerName};
use serde_json::{Map, json};

use crate::{graph, now, started, step};

/// Returns a document of a start and three transforms in a chain, `z` then `m` then `a`, written in that order, with the output `{"done": true}`.
fn chain() -> check::Graph {
    graph(&json!({
        "kinegraph": 1,
        "name": "chain",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "z", "kind": "transform@1", "with": {"value": 1}},
            {"id": "m", "kind": "transform@1", "with": {"value": 2}},
            {"id": "a", "kind": "transform@1", "with": {"value": 3}}
        ],
        "edges": [{"from": "start", "to": "z"}, {"from": "z", "to": "m"}, {"from": "m", "to": "a"}],
        "output": {"done": true}
    }))
}

/// Returns the state of the chain's run after the step that starts it, in which every firing has settled.
fn settled(graph: &check::Graph) -> State {
    step(graph, None, &started("start", json!({})))
        .unwrap()
        .state
}

/// A quiet run with a firing that has not settled has stalled: it fails with `run.stalled`, naming the nodes that hold such a firing in the document's order.
///
/// Scenario: a document of a trigger `start`, a chain of transforms `z`, `m` and `a`, written in that order, and a second trigger `t` written last, which `z` joins with `start` by `all_success`. The run's state is built as the page calls a stall: `start` has succeeded, and `t`, `z`, `m` and `a` are pending, so nothing is ready, since `z` waits for an edge from `t` and a trigger is fired only by a start; and nothing is open. The state's keys order the four `a`, `m`, `t`, `z`.
///
/// Expected behavior:
/// - the run ends as failed, with the error type `run.stalled`;
/// - its `details` are `{"nodes": ["z", "m", "a", "t"]}`, in the document's order.
#[test]
fn a_quiet_run_with_a_pending_firing_fails_as_stalled_naming_its_nodes_in_order() {
    let graph = graph(&json!({
        "kinegraph": 1,
        "name": "stalled",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "z", "kind": "transform@1", "join": "all_success", "with": {"value": 1}},
            {"id": "m", "kind": "transform@1", "with": {"value": 2}},
            {"id": "a", "kind": "transform@1", "with": {"value": 3}},
            {"id": "t", "kind": "on_start@1"}
        ],
        "edges": [
            {"from": "start", "to": "z"},
            {"from": "t", "to": "z"},
            {"from": "z", "to": "m"},
            {"from": "m", "to": "a"}
        ]
    }));
    let mut state = step(&graph, None, &started("start", json!({})))
        .unwrap()
        .state;
    for node in ["t", "z", "m", "a"] {
        let firing = Firing {
            node: Name(node.to_owned()),
            tag: root_tag(),
        };
        state.firings.insert(firing, Reached::Pending);
    }
    let Some(Ended::Failed { error }) = ending(&graph, &state) else {
        panic!("a stalled run fails");
    };
    assert_eq!(
        EngineErrorType::of(&error.error_type),
        Some(EngineErrorType::RunStalled)
    );
    assert_eq!(
        error.details,
        json!({"nodes": ["z", "m", "a", "t"]}).as_object().cloned()
    );
}

/// A quiet run whose every firing has settled completes, with the document's output; a run with a job or a timer open is not quiet, and has no ending yet.
///
/// Scenario: the chain's state once every firing has settled; then the same state with a job open and no timer; then with a timer open and no job.
///
/// Expected behavior:
/// - the first ends as completed, with the output `{"done": true}`;
/// - the second, with a job open, has no ending;
/// - the third, with a timer open, has no ending either.
#[test]
fn a_quiet_run_with_every_firing_settled_completes() {
    let graph = chain();
    let mut state = settled(&graph);
    assert_eq!(
        ending(&graph, &state),
        Some(Ended::Completed {
            output: json!({"done": true})
        })
    );
    let firing = Firing {
        node: Name("a".to_owned()),
        tag: root_tag(),
    };
    let job = OpenJob {
        firing: firing.clone(),
        attempt: NonZeroU32::MIN,
        config: Map::new(),
        secrets: Vec::new(),
    };
    let mut with_a_job = state.clone();
    with_a_job.jobs.insert(JobKey("[]".to_owned()), job);
    assert_eq!(ending(&graph, &with_a_job), None);
    let timer = OpenTimer {
        name: TimerName::Wait,
        firing,
        set_at: now(),
        at: now(),
    };
    state.timers.insert(TimerKey("[]".to_owned()), timer);
    assert_eq!(ending(&graph, &state), None);
}
