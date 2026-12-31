// SPDX-License-Identifier: Apache-2.0
//! How the firing of a mounted process closes (machine §5.3, §5.4): by an emission of its work on a port that closes, which arrives as an occurrence of its own, or on `failed`, where its work failed. Such a firing has succeeded, with the one port that it closed on active: a node that stays open says through a port that its work failed (foundations §2.3).
//!
//! Each port of a mounted process that this build carries out closes, as the start holds it ([`NotCarriedOut::Mounted`](crate::NotCarriedOut::Mounted)), so the first emission that is taken ends its firing.

use check::{Graph, Manifested, Mounted, Node, Shape};
use graphs::Name;
use runs::state::TokenId;
use runs::{
    Attempt, Command, Emitted, Error, Failure, Firing, Instant, Phase, Reached, Settled,
    Settlement, State, Taken, Violation,
};
use serde_json::{Value, json};

use crate::attempts::{error_violated, judged_failure};
use crate::phase::advance;
use crate::ready::{fire_ready, succeeded_on};
use crate::values::violation::entered;
use crate::{errors, job_key};

/// Returns whether the work of `attempt`, which a step of a run of `graph` asked for, is a mounted process's, which a program does that a runner mounts (manifest §1), and no worker is handed.
#[must_use]
pub fn is_mounted(graph: &Graph, attempt: &Attempt) -> bool {
    match graph.node(&attempt.node).map(Node::shape) {
        Some(Shape::Mounted(_)) => true,
        Some(
            Shape::Trigger(_)
            | Shape::Transform(_)
            | Shape::Choice(_)
            | Shape::Wait(_)
            | Shape::Effect(_)
            | Shape::Receive(_),
        )
        | None => false,
    }
}

/// Returns the port on which a node that stays open closes where its work failed: `failed` (foundations §2.3).
pub(crate) fn failed_port() -> Name {
    Name("failed".to_owned())
}

/// Closes the firing `firing` of a mounted process on `failed` with `error`, by the token `id`, which `state` then holds, and returns the firing's end (foundations §2.3, machine §5.3). Where the machine makes the closing, of an attempt that failed or of a configuration that did, the token has its firing's key and its port as its id (machine §4), [`TokenId::Firing`].
pub(crate) fn closed_on_failed(
    state: &mut State,
    firing: &Firing,
    id: TokenId,
    error: &Error,
) -> Reached {
    let (closed, token) = succeeded_on(firing, failed_port(), id, json!(error));
    state.tokens.push(token);
    closed
}

/// Returns the failure that `settled` of the attempt at the work of a mounted process, whose node holds `manifested`, comes to while its firing is open (machine §5.3): of one that the program gave, the failure as it is judged against what the kind states ([`judged_failure`]); one that the engine made, as it stands; and `closing.missing`, where the work ended and had closed nothing. An attempt at such work gives no result (machine §2), so one that gave one had closed nothing either.
pub(crate) fn failed(manifested: &Manifested, settled: &Settled) -> Failure {
    match settled {
        Settled::Given(Settlement::Failure(failure)) => judged_failure(manifested, failure),
        Settled::Made(made) => made.failure().clone(),
        Settled::Nothing | Settled::Given(Settlement::Result(_)) => errors::closing_missing(),
    }
}

/// Returns the state and the commands, before its end, of the step that takes `emitted` at `now`; or none where the emission is refused, which changes nothing and takes no id, so that a later emission with its id is judged afresh (law 5, machine §5.4, foundations §2.5).
///
/// It is refused, in the order of law 5, where the run has ended, or its firing is closed, since each firing of a run that has ended is; and where the run has no such firing or port: a firing that has not started has no work that could emit, and the work of a mounted process alone emits so. An emission whose id was taken changes nothing, whatever it carries (law 4, machine §2), so its payload is not judged.
///
/// One that is taken makes a token with its id, and ends its firing. Where its payload passes, as [`payload_violation`] says, the token is on the emission's port and holds the payload. Where it does not, the emission becomes a closing on `failed`, with `emission.violated` as its error (types §2.5). Either way the job is open no more, and the step asks `cancel` for it, first of its commands (machine §6): the work that emitted is still at work. Every node that then becomes ready fires.
pub(crate) fn emitted(
    graph: &Graph,
    state: &State,
    emitted: &Emitted,
    now: Instant,
) -> Option<(State, Vec<Command>)> {
    let Emitted {
        id,
        firing,
        port,
        payload,
    } = emitted;
    if state.firings.get(firing).map(Reached::phase) != Some(Phase::Running) {
        return None;
    }
    let mounted = match graph.node(&firing.node)?.shape() {
        Shape::Mounted(mounted) => mounted,
        Shape::Trigger(_)
        | Shape::Transform(_)
        | Shape::Choice(_)
        | Shape::Wait(_)
        | Shape::Effect(_)
        | Shape::Receive(_) => return None,
    };
    if !(mounted.ports().contains_key(port) || *port == failed_port()) {
        return None;
    }
    let arrival = Taken::Arrival { id: id.clone() };
    if state.taken.contains(&arrival) {
        return None;
    }
    let mut state = state.clone();
    state.taken.insert(arrival);
    let token_id = TokenId::Arrival(id.clone());
    let closed = match payload_violation(mounted, port, payload) {
        None => {
            let (closed, token) = succeeded_on(firing, port.clone(), token_id, payload.clone());
            state.tokens.push(token);
            closed
        }
        Some(violation) => {
            let error = errors::emission_violated(&violation);
            closed_on_failed(&mut state, firing, token_id, &error)
        }
    };
    if let Some(reached) = state.firings.get_mut(firing) {
        advance(reached, closed);
    }
    let job = job_key(&state.run, &firing.node, &firing.tag);
    state.jobs.remove(&job);
    let mut commands = vec![Command::Cancel { key: job }];
    commands.extend(fire_ready(graph, &mut state, now));
    Some((state, commands))
}

/// Returns nothing where `payload` passes what `port` of `mounted` takes, or the violation that describes it: on `failed`, the errors that the kind states and no other ([`error_violated`], errors §4); on each other port, a value's bound and the port's schema (types §2.5, bounds §1).
fn payload_violation(mounted: &Mounted, port: &Name, payload: &Value) -> Option<Violation> {
    match mounted.ports().get(port) {
        Some(stated) => entered(Some(stated.validator()), payload),
        None => error_violated(mounted.manifested(), payload, |_| false),
    }
}
