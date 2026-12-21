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
