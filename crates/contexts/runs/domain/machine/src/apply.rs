// SPDX-License-Identifier: Apache-2.0
//! The one function that every runner drives (machine §1): a step takes one occurrence in, fires what becomes ready, and ends a run that is quiet.

use check::Graph;
use graphs::Digest;
use runs::{Command, Instant, Occurrence, State};

use crate::attempts::attempt_settled;
use crate::not_applied::carried_out;
use crate::start::{Started, start};
use crate::timer::timer_fired;
use crate::{NotApplied, end, ready};

/// What one step gives (machine §1): the run's state after it, and the commands that it asks for, in the order of machine §6.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// The run's state after the step.
    pub state: State,
    /// The commands that the step asks for, in their order.
    pub commands: Vec<Command>,
}

/// Returns the step that `occurrence`, recorded at `now`, makes of the run whose state is `state`, or of a run that has not started where `state` is none (machine §1). `graph` is the checked graph of the run's revision, and `revision` the digest that names the revision that releases made of it (deployments §1), which a run pins at its start.
///
/// A `started` starts a run where none has started: its trigger fires (machine §5.1), every node that becomes ready fires, and a run that is then quiet ends (machine §5.10). A run that waits or whose effect is at work stays open past that step, with its timers and its jobs open.
///
/// Where a state is given, three rules hold of the three occurrences that this build takes:
/// - a `timer_fired` of a timer that is open, and an `attempt_settled` of the newest attempt of a job that is open, are taken: the key is taken, the timer closes or the settlement is judged and the job asks for another attempt or closes, its firing settles where it ends, every node that becomes ready fires, and a run that is then quiet ends (machine §5.3, §5.5);
/// - an occurrence whose id was taken changes nothing: a `started`, since a runner hands a step the state of the run that an occurrence names, a `timer_fired` of a timer that has fired, and an `attempt_settled` of an attempt that settled (law L4);
/// - an occurrence that names something of the run that is not open changes nothing, and records no taken id: a `timer_fired` of a key that the run never set or whose firing is closed (machine §5.5), and an `attempt_settled` of an attempt that the run never asked for or after which it asked for another. After a run's end nothing is open, so every occurrence changes nothing (machine §5.10).
///
/// An `attempt_settled` of this build holds what a worker settled, and is judged as errors §4 judges a worker's settlement. An attempt that a runner ends itself, as with `attempt.lost` or `attempt.timed_out`, has no occurrence of its own yet: it comes with the runner that ends one. One that comes through `attempt_settled` is taken and judged as a worker's, and fails as `failure.violated` at `/type`, since the kind does not state its type. The step does not yet give back what it made of a settlement, as a verdict that a runner could answer a worker's `settle` with.
///
/// A stop and a message are not occurrences of this build: each comes with its own change.
///
/// The function reads nothing but its arguments: no clock, no random source and no network (law L1).
///
/// # Errors
///
/// Returns [`NotApplied`]: where a start's graph holds what this build does not carry out, or names a node that is not one of its triggers; where an occurrence that is not a start comes before the run has started; and where the state is of another revision. A step that is not a start returns [`NotApplied::NotCarriedOut`] only where a schema of an effect's kind is one that the validator cannot read, which the start refuses, so a run that started never meets it.
pub fn apply(
    graph: &Graph,
    revision: &Digest,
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
                carried_out(graph)?;
                let started = Started {
                    run,
                    trigger,
                    event,
                    input,
                    space,
                };
                let mut state = start(graph, revision, &started, now)?;
                let mut commands = ready::fire_ready(graph, &mut state, now)?;
                commands.extend(end::end(graph, &mut state));
                Ok(Step { state, commands })
            }
            Occurrence::AttemptSettled {
                key: _,
                settlement: _,
            }
            | Occurrence::TimerFired { key: _ } => Err(NotApplied::NoRun),
        };
    };
    if state.revision != *revision {
        return Err(NotApplied::OtherRevision);
    }
    let taken = match occurrence {
        Occurrence::TimerFired { key } => timer_fired(graph, state, key, now)?,
        Occurrence::AttemptSettled { key, settlement } => {
            attempt_settled(graph, state, key, settlement, now)?
        }
        Occurrence::Started {
            run: _,
            trigger: _,
            event: _,
            input: _,
            space: _,
        } => None,
    };
    Ok(taken.map_or_else(
        || Step {
            state: state.clone(),
            commands: Vec::new(),
        },
        |(mut state, mut commands)| {
            commands.extend(end::end(graph, &mut state));
            Step { state, commands }
        },
    ))
}
