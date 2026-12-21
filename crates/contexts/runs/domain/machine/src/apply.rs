// SPDX-License-Identifier: Apache-2.0
//! The one function that every runner drives (machine §1): a step takes one occurrence in, fires what becomes ready, and ends a run that is quiet.

use check::Graph;
use graphs::Digest;
use runs::{Command, Instant, Occurrence, State};

use crate::not_applied::carried_out;
use crate::start::{Started, start};
use crate::timer::timer_fired;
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
/// A `started` starts a run where none has started: its trigger fires (machine §5.1), every node that becomes ready fires, and a run that is then quiet ends (machine §5.10). A run that waits stays open past that step, with its timers open.
///
/// Where a state is given, three rules hold of the three occurrences that this build takes:
/// - a `timer_fired` of a timer that is open is taken: the timer closes, its key is taken, its firing settles, every node that becomes ready fires, and a run that is then quiet ends (machine §5.5);
/// - an occurrence whose id was taken changes nothing: a `started`, since a runner hands a step the state of the run that an occurrence names, and a `timer_fired` of a timer that has fired (law L4);
/// - an occurrence that names something of the run that is not open changes nothing, and records no taken id: a `timer_fired` of a key that the run never set or whose firing is closed (machine §5.5), and an `attempt_settled`, since this build opens no job. After a run's end nothing is open, so every occurrence changes nothing (machine §5.10).
///
/// A stop and a message are not occurrences of this build: each comes with its own change.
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
                let mut commands = ready::fire_ready(revision.graph, &mut state, now);
                commands.extend(end::end(revision.graph, &mut state));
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
    let taken = match occurrence {
        Occurrence::TimerFired { key } => timer_fired(revision.graph, state, key, now),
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
        } => None,
    };
    Ok(taken.map_or_else(
        || Step {
            state: state.clone(),
            commands: Vec::new(),
        },
        |(mut state, mut commands)| {
            commands.extend(end::end(revision.graph, &mut state));
            Step { state, commands }
        },
    ))
}
