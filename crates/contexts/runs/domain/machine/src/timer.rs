// SPDX-License-Identifier: Apache-2.0
//! A timer that fires (machine §5.5): of the timers that this build sets, a wait's, which settles its firing as succeeded and emits on `main`.

use std::collections::BTreeSet;

use check::Graph;
use graphs::Name;
use runs::{
    Command, Instant, OpenTimer, Phase, Reached, State, Taken, TimerKey, TimerName, Token, TokenId,
};
use serde_json::json;

use crate::phase::advance;
use crate::{end, ready};

/// Returns the state and the commands of the step that takes the `timer_fired` of `key` at `now`, or none where `key` names no open timer: a timer that has fired, of a firing that is closed, of a run that has ended, or that the run never set. Such an occurrence changes nothing and records no taken id (machine §5.5).
///
/// The timer closes and its key is taken. A wait's firing succeeds, through `advance`, and emits on `main` an object of two members (kinds §4): `resumed_at`, `now`, the instant at which the wait ended; and `waited_seconds`, the instant that the timer was set to less the instant at which it was set, which is the length of the wait that was set and not the time that passed. Every node that then becomes ready fires, and a run that is then quiet ends.
pub(crate) fn timer_fired(
    graph: &Graph,
    state: &State,
    key: &TimerKey,
    now: Instant,
) -> Option<(State, Vec<Command>)> {
    let timer = state.timers.get(key)?;
    if state.firings.get(&timer.firing).map(Reached::phase) != Some(Phase::Running) {
        return None;
    }
    let mut state = state.clone();
    let OpenTimer {
        name,
        firing,
        set_at,
        at,
    } = state.timers.remove(key)?;
    state.taken.insert(Taken::TimerFired { key: key.clone() });
    match name {
        TimerName::Wait => {
            let succeeded = Reached::Succeeded {
                active: BTreeSet::from([Name::main()]),
            };
            if let Some(reached) = state.firings.get_mut(&firing) {
                advance(reached, succeeded);
            }
            state.tokens.push(Token {
                id: TokenId::Firing,
                node: firing.node,
                port: Name::main(),
                tag: firing.tag,
                payload: json!({"resumed_at": now, "waited_seconds": at.seconds_since(set_at)}),
            });
        }
    }
    let mut commands = ready::fire_ready(graph, &mut state, now);
    commands.extend(end::end(graph, &mut state));
    Some((state, commands))
}
