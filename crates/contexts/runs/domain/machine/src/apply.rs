// SPDX-License-Identifier: Apache-2.0
//! The one function that every runner drives (machine §1): a step takes one occurrence in, fires what becomes ready, and ends a run that is quiet.

use check::Graph;
use graphs::Digest;
use runs::{Command, Instant, MessageReply, Occurrence, Started, State};

use crate::attempts::attempt_settled;
use crate::attempts::mounted::emitted;
use crate::message::message_arrived;
use crate::not_applied::carried_out;
use crate::start::start;
use crate::timer::timer_fired;
use crate::{NotApplied, end, ready};

/// What one step gives (machine §1): the run's state after it, the commands that it asks for, in the order of machine §6, and of a message what the machine made of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// The run's state after the step.
    pub state: State,
    /// The commands that the step asks for, in their order.
    pub commands: Vec<Command>,
    /// What the machine made of the message that the step took, which whoever sent it is answered: its verdict, and the violation of one that is violated. It is none of any other occurrence.
    pub message: Option<MessageReply>,
}

/// Returns the step that `occurrence`, recorded at `now`, makes of the run whose state is `state`, or of a run that has not started where `state` is none (machine §1). `graph` is the checked graph of the run's revision, and `revision` the digest that names the revision that releases made of it (deployments §1), which a run pins at its start.
///
/// A `started` starts a run where none has started: its trigger fires (machine §5.1), every node that becomes ready fires, and a run that is then quiet ends (machine §5.10). A run that waits or whose effect is at work stays open past that step, with its timers and its jobs open.
///
/// Where a state is given, a `message` gets the first verdict of foundations §2.5 that applies, which the step gives back. The state holds each verdict but `run_ended`, a duplicate's too (law L4), and that alone where the message is refused. One that a receive admits is a token on the receive's `main` under a tag of its own, and each node of the receive's region gets its firing under that tag; every node that becomes ready fires (machine §5.8). Three rules hold of the four other occurrences that this build takes:
/// - a `timer_fired` of a timer that is open, and an `attempt_settled` of the newest attempt of a job that is open, are taken: the key is taken, the timer closes or the settlement is judged and the job asks for another attempt or closes, its firing settles where it ends, every node that becomes ready fires, and a run that is then quiet ends (machine §5.3, §5.5). An `emitted` that law 5 does not refuse is taken too: its id is taken, its token ends its firing, and the step asks `cancel` for the firing's job first (machine §5.4);
/// - an occurrence whose id was taken changes nothing: a `started`, since a runner hands a step the state of the run that an occurrence names, a `timer_fired` of a timer that has fired, an `attempt_settled` of an attempt that settled, and an `emitted` whose id an arrival that was taken had (law L4);
/// - an occurrence that names something of the run that is not open changes nothing, and records no taken id: a `timer_fired` of a key that the run never set or whose firing is closed (machine §5.5), an `attempt_settled` of an attempt that the run never asked for, after which it asked for another or whose firing closed (machine §5.9), and an `emitted` of a firing that is closed or that the run does not have, or on a port that its node does not have (law L5). After a run's end nothing is open, so every occurrence changes nothing (machine §5.10), a message's too, whose verdict then is `run_ended`.
///
/// An `attempt_settled` holds what a worker gave, which is judged as errors §4 judges a worker's settlement, or a failure that the engine made of the attempt, as with `attempt.lost` or `attempt.timed_out`, which is taken as it stands (machine §2). A runner judges a worker's settlement before it records it, by [`settled`](crate::settled), which judges as the step does.
///
/// A stop is no occurrence of this build.
///
/// The function reads nothing but its arguments: no clock, no random source and no network (law L1).
///
/// # Errors
///
/// Returns [`NotApplied`]: where a start's graph holds what this build does not carry out, or names a node that is not one of its triggers; where an occurrence that is not a start comes before the run has started; and where the state is of another revision. A step that is not a start returns [`NotApplied::NotCarriedOut`] never: what a graph holds that this build does not carry out is refused at its start.
pub fn apply(
    graph: &Graph,
    revision: &Digest,
    state: Option<&State>,
    occurrence: &Occurrence,
    now: Instant,
) -> Result<Step, NotApplied> {
    let Some(state) = state else {
        return match occurrence {
            Occurrence::Started(started) => {
                carried_out(graph)?;
                let mut state = start(graph, revision, started, now)?;
                let mut commands = ready::fire_ready(graph, &mut state, now);
                commands.extend(end::end(graph, &mut state));
                Ok(Step {
                    state,
                    commands,
                    message: None,
                })
            }
            Occurrence::AttemptSettled {
                key: _,
                settlement: _,
            }
            | Occurrence::TimerFired { key: _ }
            | Occurrence::Emitted(_)
            | Occurrence::Message(_) => Err(NotApplied::NoRun),
        };
    };
    if state.revision != *revision {
        return Err(NotApplied::OtherRevision);
    }
    let mut made = None;
    let taken = match occurrence {
        Occurrence::TimerFired { key } => timer_fired(graph, state, key, now),
        Occurrence::AttemptSettled { key, settlement } => {
            attempt_settled(graph, state, key, settlement, now)
        }
        Occurrence::Emitted(emission) => emitted(graph, state, emission, now),
        Occurrence::Message(message) => {
            let judged = message_arrived(graph, state, message, now);
            made = Some(judged.reply);
            judged.taken
        }
        Occurrence::Started(Started {
            run: _,
            trigger: _,
            event: _,
            input: _,
            space: _,
        }) => None,
    };
    let (state, commands) = match taken {
        Some((mut state, mut commands)) => {
            commands.extend(end::end(graph, &mut state));
            (state, commands)
        }
        None => (state.clone(), Vec::new()),
    };
    Ok(Step {
        state,
        commands,
        message: made,
    })
}
