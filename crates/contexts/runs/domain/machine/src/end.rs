// SPDX-License-Identifier: Apache-2.0
//! The end (machine §5.10, foundations §2.3): a run that is quiet ends, with the first final status that applies, and the step asks `finish`.

use check::{Graph, Node, Shape, positions};
use graphs::{Name, OnError};
use runs::{Command, Ended, Phase, Reached, State, Status};
use serde_json::{Map, Value};

use crate::attempts::mounted::failed_port;
use crate::phase::advance;
use crate::values::reading::output_sources;
use crate::values::resolve;
use crate::values::violation::past_the_bound;
use crate::{errors, finish_key};

/// Returns how the run of `state` ends, or none while it is not quiet: while a job or a timer is open.
///
/// It is given a state as a step leaves it once it has fired all that is ready, so nothing in it is ready, and quiet is then that nothing is open (machine §5.10). Given a state with a firing still ready, it would read that firing as stalled. It is public so that the status that a step stores can be worked out again from a state (law L11).
///
/// The ending is the first of foundations §2.3's list that applies. A run that has a firing not settled has stalled, and fails with `run.stalled`. One in which a node's work failed and nothing answered for it, as `unanswered` says, fails with `run.unanswered_failure`. Each names its nodes in the document's order. Otherwise the output is worked out, over the run's input and its nodes (document §6): where it gives a value within a value's bound, the run completes with it, or with an empty object where the document leaves the output out; where it gives one past the bound, which cannot be worked out (bounds §1), the run fails with `run.no_output`, at the output; and where an expression of it fails as it runs, or it is an expression that gives no value, with `run.no_output`, at the expression's position. The first ending of the list, a stop, comes with what makes it.
#[must_use]
pub fn ending(graph: &Graph, state: &State) -> Option<Ended> {
    if !(state.jobs.is_empty() && state.timers.is_empty()) {
        return None;
    }
    let holding = |holds: &dyn Fn(&check::Node, &Reached) -> bool| -> Vec<Name> {
        graph
            .nodes()
            .iter()
            .filter(|node| {
                state
                    .firings
                    .iter()
                    .any(|(firing, reached)| firing.node == *node.id() && holds(node, reached))
            })
            .map(|node| node.id().clone())
            .collect()
    };
    let unsettled = holding(&|_, reached| !reached.phase().is_settled());
    if !unsettled.is_empty() {
        return Some(Ended::Failed {
            error: errors::stalled(&unsettled),
        });
    }
    let unanswered = holding(&|node, reached| unanswered(graph, node, reached));
    if !unanswered.is_empty() {
        return Some(Ended::Failed {
            error: errors::unanswered(&unanswered),
        });
    }
    let Some(formed) = graph.output() else {
        return Some(Ended::Completed {
            output: Value::Object(Map::new()),
        });
    };
    Some(
        match resolve(formed, &positions::output(), &output_sources(graph, state)) {
            Ok(Some(output)) if past_the_bound(&output).is_none() => Ended::Completed { output },
            Ok(Some(_) | None) => Ended::Failed {
                error: errors::no_output(&positions::output()),
            },
            Err(failed) => Ended::Failed {
                error: errors::no_output(&failed.position),
            },
        },
    )
}

/// Returns whether the work of `node` failed in a firing that has reached `reached`, and nothing answered for it (foundations §2.3): its firing failed; or it is a mounted process, whose firing closed on `failed`, and no edge leaves that port. A node that says `on_error: continue` answers for its own.
fn unanswered(graph: &Graph, node: &Node, reached: &Reached) -> bool {
    let failed = match reached {
        Reached::Failed { error: _ } => true,
        Reached::Succeeded { ports } => match node.shape() {
            Shape::Mounted(_) => {
                let port = failed_port();
                ports.contains(&port) && graph.out_edges(node.id(), &port).next().is_none()
            }
            Shape::Trigger(_)
            | Shape::Transform(_)
            | Shape::Choice(_)
            | Shape::Wait(_)
            | Shape::Effect(_)
            | Shape::Receive(_) => false,
        },
        Reached::Pending
        | Reached::Running
        | Reached::Skipped
        | Reached::UpstreamFailed
        | Reached::Cancelled => false,
    };
    failed && node.on_error() == OnError::FailRun
}

/// Ends the run of `state` where it is quiet, and returns the step's `finish`; or nothing where it is not quiet.
///
/// A run that ends as failed or cancelled settles each firing that is still pending as skipped, and each that is still running as failed, with `run.ended` (foundations §2.3); a settled firing stays as it is.
pub(crate) fn end(graph: &Graph, state: &mut State) -> Vec<Command> {
    let Some(ended) = ending(graph, state) else {
        return Vec::new();
    };
    state.status = match &ended {
        Ended::Completed { output: _ } => Status::Completed,
        Ended::Failed { error: _ } => settle_what_is_left(state, Status::Failed),
        Ended::Cancelled => settle_what_is_left(state, Status::Cancelled),
    };
    vec![Command::Finish {
        key: finish_key(&state.run),
        ended,
    }]
}

/// Settles what a run that ends with `status`, failed or cancelled, leaves: a pending firing as skipped, and a running one as failed with `run.ended`, each through `advance`. Returns `status`.
fn settle_what_is_left(state: &mut State, status: Status) -> Status {
    for reached in state.firings.values_mut() {
        let to = match reached.phase() {
            Phase::Pending => Reached::Skipped,
            Phase::Running => Reached::Failed {
                error: errors::ended(status),
            },
            Phase::Succeeded
            | Phase::Failed
            | Phase::Skipped
            | Phase::UpstreamFailed
            | Phase::Cancelled => continue,
        };
        advance(reached, to);
    }
    status
}

/// What the end settles: of a run that does not complete, what is left, over a state built by hand as a step finds it; and of a run that completes, no firing, over the states that a step hands its end.
#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;
    use std::time::Duration;

    use access::Space;
    use graphs::{EngineErrorType, Name};
    use runs::{
        Command, Ended, Firing, Instant, Occurrence, Reached, RunId, Started, State, Status,
        TimerName,
    };
    use serde_json::json;

    use super::end;
    use crate::ready::fire_ready;
    use crate::start::start;
    use crate::timer::timer_fired;
    use crate::{apply, finish_key, root_tag, timer_key};

    /// Returns the graph of a start, two transforms in a chain, `p` then `r`, and four more transforms after the start, and the state of its run once the step that starts it has completed it.
    fn left_open() -> (check::Graph, State) {
        let document = json!({
            "kinegraph": 1,
            "name": "left-open",
            "nodes": [
                {"id": "start", "kind": "on_start@1"},
                {"id": "p", "kind": "transform@1", "with": {"value": 1}},
                {"id": "r", "kind": "transform@1", "with": {"value": 2}},
                {"id": "failed", "kind": "transform@1", "with": {"value": 3}},
                {"id": "skipped", "kind": "transform@1", "with": {"value": 4}},
                {"id": "upstream_failed", "kind": "transform@1", "with": {"value": 5}},
                {"id": "cancelled", "kind": "transform@1", "with": {"value": 6}}
            ],
            "edges": [
                {"from": "start", "to": "p"},
                {"from": "p", "to": "r"},
                {"from": "start", "to": "failed"},
                {"from": "start", "to": "skipped"},
                {"from": "start", "to": "upstream_failed"},
                {"from": "start", "to": "cancelled"}
            ]
        });
        let graph = check::check(
            &check::parse(&document.to_string(), None).unwrap(),
            &check::LockFile::empty(),
        )
        .unwrap();
        let digest = format!("sha256:{}", "a".repeat(64)).parse().unwrap();
        let started = Occurrence::Started(Started {
            run: RunId("r1".to_owned()),
            trigger: Name("start".to_owned()),
            event: json!({}),
            input: json!({}),
            space: "shop".parse().unwrap(),
        });
        let now = "2026-12-21T09:30:00Z".parse().unwrap();
        let state = apply(&graph, &digest, None, &started, now).unwrap().state;
        (graph, state)
    }

    /// A quiet run with a firing pending and one running ends as stalled: the end settles the pending firing as skipped and the running one as failed with `run.ended`, leaves each settled firing as it is, stores the status, and asks `finish` with `run.stalled`.
    ///
    /// Scenario: a run of a start, two transforms in a chain, `p` then `r`, and four more after the start, completes in its start; its state is set so that `p` is pending, `r` running, and the four failed, skipped, upstream failed and cancelled, with no job and no timer open, and `end` is called.
    ///
    /// Expected behavior:
    /// - `p` is skipped;
    /// - `r` has failed with `run.ended`, whose `details` are `{"status": "failed"}`;
    /// - the start's firing is still succeeded, each of the four is as it was set, and the state's status is failed;
    /// - the one command is `finish` under the key of the run's end, failed with `run.stalled`, whose `details` are `{"nodes": ["p", "r"]}`.
    #[test]
    fn an_end_that_does_not_complete_settles_what_is_left() {
        let (graph, mut state) = left_open();
        let firing = |node: &str| Firing {
            node: Name(node.to_owned()),
            tag: root_tag(),
        };
        state.firings.insert(firing("p"), Reached::Pending);
        state.firings.insert(firing("r"), Reached::Running);
        let settled = [
            (
                "failed",
                Reached::Failed {
                    error: crate::errors::stalled(&[]),
                },
            ),
            ("skipped", Reached::Skipped),
            ("upstream_failed", Reached::UpstreamFailed),
            ("cancelled", Reached::Cancelled),
        ];
        for (node, reached) in &settled {
            state.firings.insert(firing(node), reached.clone());
        }
        state.status = Status::Running;
        let commands = end(&graph, &mut state);
        assert_eq!(state.firings[&firing("p")], Reached::Skipped);
        let Reached::Failed { error } = &state.firings[&firing("r")] else {
            panic!("a running firing fails as its run ends");
        };
        assert_eq!(
            EngineErrorType::of(&error.error_type),
            Some(EngineErrorType::RunEnded)
        );
        assert_eq!(
            error.details,
            json!({"status": "failed"}).as_object().cloned()
        );
        assert_eq!(
            state.firings[&firing("start")].phase(),
            runs::Phase::Succeeded
        );
        for (node, reached) in &settled {
            assert_eq!(&state.firings[&firing(node)], reached, "{node}");
        }
        assert_eq!(state.status, Status::Failed);
        let [
            Command::Finish {
                key,
                ended: Ended::Failed { error },
            },
        ] = commands.as_slice()
        else {
            panic!("the end asks one finish, failed");
        };
        assert_eq!(*key, finish_key(&RunId("r1".to_owned())));
        assert_eq!(
            EngineErrorType::of(&error.error_type),
            Some(EngineErrorType::RunStalled)
        );
        assert_eq!(
            error.details,
            json!({"nodes": ["p", "r"]}).as_object().cloned()
        );
    }

    /// Returns the graph that the check makes of `document`, beside an empty lock file.
    fn checked(document: &serde_json::Value) -> check::Graph {
        check::check(
            &check::parse(&document.to_string(), None).unwrap(),
            &check::LockFile::empty(),
        )
        .unwrap()
    }

    /// Ends the run of `graph` from `state`, a state as its step leaves it just before its end, and asserts that the run completes and that every firing is as it was before the end.
    fn ends_completed_as_it_was(graph: &check::Graph, mut state: State) {
        let before = state.firings.clone();
        end(graph, &mut state);
        assert_eq!(state.status, Status::Completed);
        assert_eq!(state.firings, before);
    }

    /// Law L10's second half: the end of a run that completes settles no firing, so each firing is in the same phase just before the end as after it.
    ///
    /// Scenario: a run of a start and a transform `t`, which completes in the step that starts it; and a run of a start, a wait `hold` of a minute and a transform `done` after it, which completes in the step that takes the wait's `timer_fired`. Each step is taken up to its end, and its end is then called.
    ///
    /// Expected behavior:
    /// - each end completes its run;
    /// - each firing after each end is as it was just before it.
    #[test]
    fn the_end_of_a_run_that_completes_settles_no_firing() {
        let digest = format!("sha256:{}", "a".repeat(64)).parse().unwrap();
        let now: Instant = "2026-12-21T09:30:00Z".parse().unwrap();
        let (run, trigger, event, space): (RunId, Name, _, Space) = (
            RunId("r1".to_owned()),
            Name("start".to_owned()),
            json!({}),
            "shop".parse().unwrap(),
        );
        let started = Started {
            run: run.clone(),
            trigger: trigger.clone(),
            event: event.clone(),
            input: event.clone(),
            space: space.clone(),
        };
        let at_once = checked(&json!({
            "kinegraph": 1,
            "name": "at-once",
            "nodes": [{"id": "start", "kind": "on_start@1"}, {"id": "t", "kind": "transform@1", "with": {"value": 1}}],
            "edges": [{"from": "start", "to": "t"}]
        }));
        let mut state = start(&at_once, &digest, &started, now).unwrap();
        fire_ready(&at_once, &mut state, now);
        ends_completed_as_it_was(&at_once, state);
        let held = checked(&json!({
            "kinegraph": 1,
            "name": "held",
            "nodes": [
                {"id": "start", "kind": "on_start@1"},
                {"id": "hold", "kind": "wait@1", "with": {"duration_seconds": 60}},
                {"id": "done", "kind": "transform@1", "with": {"value": true}}
            ],
            "edges": [{"from": "start", "to": "hold"}, {"from": "hold", "to": "done"}]
        }));
        let occurrence = Occurrence::Started(Started {
            run: run.clone(),
            trigger,
            event: json!({}),
            input: json!({}),
            space,
        });
        let waiting = apply(&held, &digest, None, &occurrence, now).unwrap().state;
        let key = timer_key(
            &run,
            &Name("hold".to_owned()),
            &root_tag(),
            TimerName::Wait,
            NonZeroU32::MIN,
        );
        let (state, _) =
            timer_fired(&held, &waiting, &key, now.later_by(Duration::from_mins(1))).unwrap();
        ends_completed_as_it_was(&held, state);
    }
}
