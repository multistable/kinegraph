// SPDX-License-Identifier: Apache-2.0
//! The end (machine §5.10, foundations §2.3): a run that is quiet ends, with the first final status that applies, and the step asks `finish`.

use check::Graph;
use graphs::Name;
use runs::{Command, Ended, Reached, State, Status};
use serde_json::{Map, Value};

use crate::{errors, finish_key};

/// Returns how the run of `state` ends, or none while it is not quiet: while a job or a timer is open.
///
/// The ending is the first of foundations §2.3's list that applies. A run that has a firing not settled has stalled, and fails with `run.stalled`, naming the nodes in the document's order. Otherwise it completes, with the document's output, or an empty object where the document leaves it out (document §6). The other endings of the list, a stop, a failure that nothing answered and an output that cannot be worked out, come with what makes them.
#[must_use]
pub fn ending(graph: &Graph, state: &State) -> Option<Ended> {
    if !(state.jobs.is_empty() && state.timers.is_empty()) {
        return None;
    }
    let unsettled: Vec<Name> = graph
        .nodes()
        .iter()
        .filter(|node| {
            state
                .firings
                .iter()
                .any(|(firing, reached)| firing.node == *node.id() && !reached.phase().is_settled())
        })
        .map(|node| node.id().clone())
        .collect();
    Some(if unsettled.is_empty() {
        Ended::Completed {
            output: graph
                .output()
                .cloned()
                .unwrap_or_else(|| Value::Object(Map::new())),
        }
    } else {
        Ended::Failed {
            error: errors::stalled(&unsettled),
        }
    })
}

/// Ends the run of `state` where it is quiet, and returns the step's `finish`; or nothing where it is not quiet.
///
/// A run that ends as failed or cancelled settles each firing that is still pending as skipped, and each that is still running as failed, with `run.ended` (foundations §2.3).
pub(crate) fn end(graph: &Graph, state: &mut State) -> Vec<Command> {
    let Some(ended) = ending(graph, state) else {
        return Vec::new();
    };
    let status = match ended {
        Ended::Completed { output: _ } => Status::Completed,
        Ended::Failed { error: _ } => Status::Failed,
        Ended::Cancelled => Status::Cancelled,
    };
    if status != Status::Completed {
        for reached in state.firings.values_mut() {
            match reached {
                Reached::Pending => *reached = Reached::Skipped,
                Reached::Running => {
                    *reached = Reached::Failed {
                        error: errors::ended(status),
                    }
                }
                Reached::Succeeded { active: _ }
                | Reached::Failed { error: _ }
                | Reached::Skipped
                | Reached::UpstreamFailed
                | Reached::Cancelled => {}
            }
        }
    }
    state.status = status;
    vec![Command::Finish {
        key: finish_key(&state.run),
        ended,
    }]
}

/// What the end settles of a run that does not complete, over a state built by hand as a step finds it.
#[cfg(test)]
mod tests {
    use graphs::{EngineErrorType, Name};
    use runs::{Command, Ended, Firing, Occurrence, Reached, RunId, Status};
    use serde_json::json;

    use super::end;
    use crate::{Revision, apply, finish_key, root_tag};

    /// A quiet run with a firing pending and one running ends as stalled: the end settles the pending firing as skipped and the running one as failed with `run.ended`, stores the status, and asks `finish` with `run.stalled`.
    ///
    /// Scenario: a run of a start and two transforms, `p` then `r`, completes in its start; its state is set back so that `p` is pending and `r` running, with no job and no timer open, and `end` is called.
    ///
    /// Expected behavior:
    /// - `p` is skipped;
    /// - `r` has failed with `run.ended`, whose `details` are `{"status": "failed"}`;
    /// - the start's firing is still succeeded, and the state's status is failed;
    /// - the one command is `finish` under the key of the run's end, failed with `run.stalled`, whose `details` are `{"nodes": ["p", "r"]}`.
    #[test]
    fn an_end_that_does_not_complete_settles_what_is_left() {
        let document = json!({
            "kinegraph": 1,
            "name": "left-open",
            "nodes": [
                {"id": "start", "kind": "on_start@1"},
                {"id": "p", "kind": "transform@1", "with": {"value": 1}},
                {"id": "r", "kind": "transform@1", "with": {"value": 2}}
            ],
            "edges": [{"from": "start", "to": "p"}, {"from": "p", "to": "r"}]
        });
        let graph = check::check(
            &check::parse(&document.to_string(), None).unwrap(),
            &check::LockFile::empty(),
        )
        .unwrap();
        let digest = format!("sha256:{}", "a".repeat(64)).parse().unwrap();
        let started = Occurrence::Started {
            run: RunId("r1".to_owned()),
            trigger: Name("start".to_owned()),
            event: json!({}),
            input: json!({}),
            space: "shop".parse().unwrap(),
        };
        let now = "2026-12-21T09:30:00Z".parse().unwrap();
        let revision = Revision {
            graph: &graph,
            digest: &digest,
        };
        let mut state = apply(revision, None, &started, now).unwrap().state;
        let firing = |node: &str| Firing {
            node: Name(node.to_owned()),
            tag: root_tag(),
        };
        state.firings.insert(firing("p"), Reached::Pending);
        state.firings.insert(firing("r"), Reached::Running);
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
}
