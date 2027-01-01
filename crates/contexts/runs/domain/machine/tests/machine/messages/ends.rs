// SPDX-License-Identifier: Apache-2.0
//! How a run ends that has a receive (machine §5.10, foundations §2.3): it is quiet over every firing of every tag, its status and its error are worked out over every tag, and its output is read under the root tag alone.

use graphs::EngineErrorType;
use runs::{Ended, Occurrence, Status};
use serde_json::{Value, json};

use super::{after, asking, begun, message, paying, paying_document, refunded, settled_under, tag};
use crate::effects::refund;
use crate::settlements::{Again, settlement};
use crate::{ended, graph, graph_beside, step, wait_timer};

/// Returns the `timer_fired` of the wait `hold`.
fn held() -> Occurrence {
    Occurrence::TimerFired {
        key: wait_timer("hold"),
    }
}

/// A receive holds no run open: a run that waits for nothing else ends, and a message that arrives after it is refused (foundations §2.5, machine §5.10).
///
/// Scenario: a run starts of a start, a transform after it, and a receive before a transform; and then a message arrives.
///
/// Expected behavior:
/// - the start's step completes the run, with no firing of what follows the receive;
/// - the message's step changes nothing and asks for nothing.
#[test]
fn a_receive_holds_no_run_open() {
    let graph = graph(&json!({
        "kinegraph": 1,
        "name": "closed",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "one", "kind": "transform@1", "with": {"value": 1}},
            {"id": "asked", "kind": "receive@1", "with": {"name": "nudge"}},
            {"id": "told", "kind": "transform@1", "with": {"value": 2}}
        ],
        "edges": [{"from": "start", "to": "one"}, {"from": "asked", "to": "told"}]
    }));
    let start = begun(&graph);
    assert_eq!(ended(&start), Some(&Ended::Completed { output: json!({}) }));
    assert_eq!(start.state.status, Status::Completed);
    assert_eq!(start.state.firings.len(), 2);
    let late = step(
        &graph,
        Some(&start.state),
        &message("m1", "nudge", json!(1)),
    )
    .unwrap();
    assert_eq!((&late.state, late.commands.len()), (&start.state, 0));
}

/// A run ends once every firing of every tag has settled and nothing is open under any; its output is read of the root region once the last of them has settled (foundations §2.3, types §2.2 rule 4).
///
/// Scenario: the output of `paying` is `noted`, what a transform after the start gives. Two messages arrive, the wait's timer fires, and the two refunds settle one after the other.
///
/// Expected behavior:
/// - the run is live once the timer has fired and once the first refund has settled;
/// - it completes in the second refund's step, with `noted`.
#[test]
fn a_run_ends_once_every_firing_of_every_tag_has_settled() {
    let mut document = paying_document(
        &[json!({"id": "noted", "kind": "transform@1", "with": {"value": 1}})],
        &[json!({"from": "start", "to": "noted"})],
    );
    document["output"] = json!({"noted": {"$expr": "steps.noted.output.value"}});
    let graph = graph_beside(&document, &[refund()]);
    let state = after(
        &graph,
        &begun(&graph).state,
        &[
            asking("m1", "o1", 5),
            asking("m2", "o2", 7),
            held(),
            settled_under("paid", &tag("asked", "m1"), refunded("x1")),
        ],
    );
    assert_eq!(state.status, Status::Running);
    let last = settled_under("paid", &tag("asked", "m2"), refunded("x2"));
    let last = step(&graph, Some(&state), &last).unwrap();
    assert_eq!(
        ended(&last),
        Some(&Ended::Completed {
            output: json!({"noted": 1})
        })
    );
}

/// A failure under one tag fails the run where nothing answers for it, whatever the same node did under another, and the error names the node once (foundations §2.3).
///
/// Scenario: in a run of `paying` two messages arrive and the wait's timer fires; the refund of the first fails, for good, and that of the second succeeds, once with `paid` as it stands, and once with `on_error: continue` at it. And both fail, with `paid` as it stands.
///
/// Expected behavior:
/// - nothing answers for `paid`: the run fails, with `run.unanswered_failure`, whose details name `paid` once, where one refund failed and where both did;
/// - the node answers for its own: the run completes.
#[test]
fn a_failure_under_one_tag_fails_the_run_where_nothing_answers_for_it() {
    let failure = || settlement("shop.busy", &Value::Null, Again::MayNot);
    let ending = |graph: &check::Graph, second| {
        let state = after(
            graph,
            &begun(graph).state,
            &[
                asking("m1", "o1", 5),
                asking("m2", "o2", 7),
                held(),
                settled_under("paid", &tag("asked", "m1"), failure()),
            ],
        );
        assert_eq!(state.status, Status::Running);
        let last = settled_under("paid", &tag("asked", "m2"), second);
        let last = step(graph, Some(&state), &last).unwrap();
        ended(&last).cloned()
    };
    let graph = paying(&[], &[]);
    for second in [refunded("x2"), failure()] {
        let Some(Ended::Failed { error }) = ending(&graph, second) else {
            panic!("the run has not failed");
        };
        assert_eq!(
            EngineErrorType::of(&error.error_type),
            Some(EngineErrorType::RunUnansweredFailure)
        );
        assert_eq!(
            error.details.map(Value::Object),
            Some(json!({"nodes": ["paid"]}))
        );
    }
    let mut document = paying_document(&[], &[]);
    let paid = (document["nodes"].as_array_mut().unwrap().iter_mut())
        .find(|node| node["id"] == "paid")
        .unwrap();
    paid["on_error"] = json!("continue");
    let answered = graph_beside(&document, &[refund()]);
    assert_eq!(
        ending(&answered, refunded("x2")),
        Some(Ended::Completed { output: json!({}) })
    );
}
