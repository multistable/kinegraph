// SPDX-License-Identifier: Apache-2.0
//! The one function that every runner drives (machine §1): a step takes one occurrence in, fires what becomes ready, and ends a run that is quiet.

use check::Graph;
use graphs::Digest;
use runs::{Command, Instant, Occurrence, State};

use crate::not_applied::carried_out;
use crate::start::{Started, start};
use crate::{NotApplied, end, ready};

/// A revision: a checked graph, with the digest that names the revision that it is (machine §1, deployments §1). The pair stands until the check gives a graph its revision's digest.
#[derive(Clone, Copy, Debug)]
pub struct Revision<'g> {
    /// The checked graph.
    pub graph: &'g Graph,
    /// The digest of the revision.
    pub digest: &'g Digest,
}

/// What one step gives (machine §1): the run's state after it, and the commands that it asks for, in the order of machine §6.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// The run's state after the step.
    pub state: State,
    /// The commands that the step asks for, in their order.
    pub commands: Vec<Command>,
}

/// Returns the step that `occurrence`, recorded at `now`, makes of the run whose state is `state`, or of a run that has not started where `state` is none (machine §1).
///
/// A `started` starts a run where none has started: its trigger fires (machine §5.1), every node that becomes ready fires, and a run that is then quiet ends (machine §5.10). Where a state is given, every occurrence changes nothing: a run of this build ends in the step that starts it, so a state that exists is of a run that has ended, and after a run's end an occurrence changes nothing (machine §5.10). That holds of a `started` whatever run's id it carries; a runner hands a step the state of the run that an occurrence names, so one of this run's id is a duplicate (law L4).
///
/// The function reads nothing but its arguments: no clock, no random source and no network (law L1).
///
/// # Errors
///
/// Returns [`NotApplied`]: where a start's graph holds what this build does not carry out, or names a node that is not one of its triggers; where an occurrence that is not a start comes before the run has started; and where the state is of another revision.
pub fn apply(
    revision: Revision<'_>,
    state: Option<&State>,
    occurrence: &Occurrence,
    now: Instant,
) -> Result<Step, NotApplied> {
    let Some(state) = state else {
        return match occurrence {
            Occurrence::Started {
                run,
                trigger,
                event,
                input,
                space,
            } => {
                carried_out(revision.graph)?;
                let started = Started {
                    run,
                    trigger,
                    event,
                    input,
                    space,
                };
                let mut state = start(revision, &started, now)?;
                ready::fire_ready(revision.graph, &mut state);
                let commands = end::end(revision.graph, &mut state);
                Ok(Step { state, commands })
            }
            Occurrence::AttemptSettled {
                key: _,
                settlement: _,
            }
            | Occurrence::TimerFired { key: _ } => Err(NotApplied::NoRun),
        };
    };
    if state.revision != *revision.digest {
        return Err(NotApplied::OtherRevision);
    }
    match occurrence {
        Occurrence::Started {
            run: _,
            trigger: _,
            event: _,
            input: _,
            space: _,
        }
        | Occurrence::AttemptSettled {
            key: _,
            settlement: _,
        }
        | Occurrence::TimerFired { key: _ } => Ok(Step {
            state: state.clone(),
            commands: Vec::new(),
        }),
    }
}
