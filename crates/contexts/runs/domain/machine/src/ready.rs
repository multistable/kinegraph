// SPDX-License-Identifier: Apache-2.0
//! What a step fires once its occurrence is taken in: every node that has become ready, and every node that those firings make ready, until no node is ready without another occurrence (foundations, statement 6); and the one end of a firing that succeeds with one port active and emits on it, `main`, which a trigger, a transform, a wait and an effect each come to, or the port on which a mounted process closes.

pub(crate) mod edge;
pub(crate) mod join;

use std::collections::BTreeSet;
use std::convert::Infallible;
use std::num::NonZeroU32;
use std::time::Duration;

use check::{Choice, DurationSeconds, Edge, Graph, Mode, Node, Shape, Transform, Wait, positions};
use graphs::Name;
use runs::state::TokenId;
use runs::{Command, Firing, Instant, OpenTimer, Phase, Reached, State, TimerName, Token};
use serde_json::{Map, Value, json};

use crate::attempts::first_attempt;
use crate::attempts::mounted::closed_on_failed;
use crate::phase::advance;
use crate::regions::{ReadUnder, Region, pending};
use crate::values::guard::holds;
use crate::values::reading::node_sources;
use crate::values::violation::past_the_bound;
use crate::values::{Failed, resolve};
use crate::{EdgeState, ErrorEdge, Judgment, Port, edge_state, errors, judge, timer_key};

/// Fires what is ready in the run of `state` at `now`, under every tag, and returns the commands that the firings ask for, in machine §6's order: those of the firings under the root tag, and then those under each other tag, tag by tag, in the order of foundations §2.4, as [`pending`] gives them. A firing under a tag that a message made is read by none under another, so no tag is fired twice. It leaves no pending firing that a join can judge, under any tag, so a message that arrives next has its own tag alone to fire, by [`fire_under`].
pub(crate) fn fire_ready(graph: &Graph, state: &mut State, now: Instant) -> Vec<Command> {
    let mut commands = fire_under(graph, state, &Region::root(graph), now);
    for region in pending(graph, state) {
        commands.extend(fire_under(graph, state, &region, now));
    }
    commands
}

/// Fires each node under the tag of `region` whose firing is pending and whose join can judge, pass after pass over the nodes in the document's order, until a pass moves none; returns the commands that the firings ask for.
///
/// A join that is satisfied fires its node: a transform settles at once, as [`transformed`] says, and so does a choice, as [`chose`] says (kinds §2). A wait sets its timer, to `now` and its `duration_seconds` more, and runs until the timer fires (kinds §4, machine §5.2). A join that is not satisfied settles its node as skipped or as upstream failed (foundations §2.2). A trigger settles at the start, so none is met pending here.
///
/// An effect and a mounted process each start their first attempt, through [`first_attempt`], and run until an attempt settles or, of a mounted process, until its work closes the firing. Where the configuration cannot be worked out or does not pass, an effect's firing fails at once, and a mounted process's closes at once on `failed` (machine §5.2, foundations §2.3).
///
/// The commands come in the order of the document's nodes, whichever pass made each node ready (machine §6, items 4 and 5): each node fires once under a tag, so its place in the document orders them.
pub(crate) fn fire_under(
    graph: &Graph,
    state: &mut State,
    region: &Region<'_>,
    now: Instant,
) -> Vec<Command> {
    let mut asked: Vec<(usize, Command)> = Vec::new();
    loop {
        let mut moved = false;
        for (place, node) in graph.nodes().iter().enumerate() {
            let firing = region.firing(node.id());
            if state.firings.get(&firing).map(Reached::phase) != Some(Phase::Pending) {
                continue;
            }
            let Some(judgment) = judgment(graph, state, region, node) else {
                continue;
            };
            let reached = match judgment {
                Judgment::Satisfied => match node.shape() {
                    Shape::Transform(transform) => {
                        let sources = node_sources(graph, state, region, node.id(), now);
                        transformed(state, place, &firing, transform, sources)
                    }
                    Shape::Choice(choice) => {
                        let sources = node_sources(graph, state, region, node.id(), now);
                        chose(state, place, &firing, choice, &sources)
                    }
                    Shape::Wait(wait) => {
                        let Some(command) = set_timer(state, &firing, wait, now) else {
                            continue;
                        };
                        runs(&mut asked, place, command)
                    }
                    Shape::Effect(effect) => {
                        let held = effect.manifested();
                        first_attempt(graph, state, place, node, held, region, now).map_or_else(
                            |error| Reached::Failed { error },
                            |command| runs(&mut asked, place, command),
                        )
                    }
                    Shape::Mounted(mounted) => {
                        let held = mounted.manifested();
                        first_attempt(graph, state, place, node, held, region, now).map_or_else(
                            |error| closed_on_failed(state, &firing, TokenId::Firing, &error),
                            |command| runs(&mut asked, place, command),
                        )
                    }
                    // A trigger settles at the start, and a receive has no firing.
                    Shape::Trigger(_) | Shape::Receive(_) => continue,
                },
                Judgment::Skipped => Reached::Skipped,
                Judgment::UpstreamFailed => Reached::UpstreamFailed,
            };
            if let Some(current) = state.firings.get_mut(&firing) {
                moved |= advance(current, reached);
            }
        }
        if !moved {
            asked.sort_by_key(|(place, _)| *place);
            return asked.into_iter().map(|(_, command)| command).collect();
        }
    }
}

/// Puts `command`, which a firing of the node at `place` asks for as it starts, among what the step asks for, and returns what the firing has then reached: it runs until what it asked for ends.
fn runs(asked: &mut Vec<(usize, Command)>, place: usize, command: Command) -> Reached {
    asked.push((place, command));
    Reached::Running
}

/// Returns the end of `firing` where it succeeds with `main` active, and the token that it emits on `main`, which holds `payload`.
pub(crate) fn succeeded_on_main(firing: &Firing, payload: Value) -> (Reached, Token) {
    succeeded_on(firing, Name::main(), TokenId::Firing, payload)
}

/// Returns the end of `firing` where it succeeds with `port` alone active, and the token that it emits there, which has the id `id` and holds `payload`.
pub(crate) fn succeeded_on(
    firing: &Firing,
    port: Name,
    id: TokenId,
    payload: Value,
) -> (Reached, Token) {
    let token = Token {
        id,
        node: firing.node.clone(),
        port: port.clone(),
        tag: firing.tag.clone(),
        payload,
    };
    let succeeded = Reached::Succeeded {
        ports: BTreeSet::from([port]),
    };
    (succeeded, token)
}

/// Settles the transform `transform`, of the node at `place`, whose firing is `firing`, over `sources`, what it reads, and returns its firing's end: it succeeds and emits on `main` an object whose one key, `value`, holds what its value gives, left out where it gives none; or fails, with `expression.failed`, where an expression of its value fails as it runs (kinds §2), and with `emission.violated` where its value is past a value's bound (bounds §1, types §2.5). Its value is held to the bound alone, since the checked graph gives a transform no validator of its port's schema, and the object that holds it on `main` is not counted.
fn transformed(
    state: &mut State,
    place: usize,
    firing: &Firing,
    transform: &Transform,
    sources: Map<String, Value>,
) -> Reached {
    match resolve(
        transform.value(),
        &positions::transform_value(place),
        &Value::Object(sources),
    ) {
        Ok(value) => {
            if let Some(violation) = value.as_ref().and_then(past_the_bound) {
                return Reached::Failed {
                    error: errors::emission_violated(&violation),
                };
            }
            let payload = value.map_or_else(|| json!({}), |value| json!({"value": value}));
            let (succeeded, token) = succeeded_on_main(firing, payload);
            state.tokens.push(token);
            succeeded
        }
        Err(failed) => Reached::Failed {
            error: errors::expression_failed(&failed.position),
        },
    }
}

/// Settles the choice `choice`, of the node at `place`, whose firing is `firing`, over `sources`, what its guards read, and returns its firing's end (kinds §2). It succeeds with the ports that [`chosen`] gives active, and emits on each, in that order, an object whose one key, `active_ports`, lists them; where none is active it emits nothing, and every edge that leaves it is not taken. It fails, with `expression.failed` at the guard, where a guard that it reads cannot be evaluated (foundations §2.2), and with `emission.violated` where what it emits is past a value's bound: that object is whole what the engine works out, so it is held whole (bounds §1, types §2.5).
fn chose(
    state: &mut State,
    place: usize,
    firing: &Firing,
    choice: &Choice,
    sources: &Map<String, Value>,
) -> Reached {
    match chosen(choice, place, sources) {
        Ok(active) => {
            let payload = json!({"active_ports": active});
            if let Some(violation) = past_the_bound(&payload) {
                return Reached::Failed {
                    error: errors::emission_violated(&violation),
                };
            }
            state.tokens.extend(active.iter().map(|port| Token {
                id: TokenId::Firing,
                node: firing.node.clone(),
                port: port.clone(),
                tag: firing.tag.clone(),
                payload: payload.clone(),
            }));
            Reached::Succeeded {
                ports: active.into_iter().collect(),
            }
        }
        Err(failed) => Reached::Failed {
            error: errors::expression_failed(&failed.position),
        },
    }
}

/// Returns the ports that `choice`, of the node at `place`, makes active over `sources`, in the order of its cases: under `first_match` the port of the first case whose guard holds, and under `all_matches` the port of every case whose guard holds; where none holds, its `default_port`, or none where it states none (kinds §2). The guards are read in the order of the cases, and under `first_match` none after the first that holds is read.
///
/// # Errors
///
/// Returns where the first guard read that cannot be evaluated stands.
fn chosen(
    choice: &Choice,
    place: usize,
    sources: &Map<String, Value>,
) -> Result<Vec<Name>, Failed> {
    let mut active = Vec::new();
    for (index, case) in choice.cases().iter().enumerate() {
        if holds(case.when(), &positions::case_guard(place, index), sources)? {
            active.push(case.port().clone());
            match choice.mode() {
                Mode::FirstMatch => break,
                Mode::AllMatches => {}
            }
        }
    }
    if active.is_empty() {
        active.extend(choice.default_port().cloned());
    }
    Ok(active)
}

/// Opens the timer of the wait whose firing is `firing`, set at `now` to its `duration_seconds` later, and returns its `set_timer`; or nothing where its duration is an expression, which the start refuses, so none is met here.
fn set_timer(state: &mut State, firing: &Firing, wait: &Wait, now: Instant) -> Option<Command> {
    let seconds = match wait.duration_seconds() {
        DurationSeconds::Literal(seconds) => seconds.get(),
        DurationSeconds::Expression(_) => return None,
    };
    let at = now.later_by(Duration::from_secs(u64::from(seconds)));
    let key = timer_key(
        &state.run,
        &firing.node,
        &firing.tag,
        TimerName::Wait,
        NonZeroU32::MIN,
    );
    let timer = OpenTimer {
        name: TimerName::Wait,
        firing: firing.clone(),
        set_at: now,
        at,
    };
    state.timers.insert(key.clone(), timer);
    Some(Command::SetTimer { key, at })
}

/// Returns what the node's join comes to over its in-edges under the tag of `region`, or none while one of them has no state.
fn judgment(graph: &Graph, state: &State, region: &Region<'_>, node: &Node) -> Option<Judgment> {
    let states: Vec<Option<EdgeState>> = graph
        .in_edges(node.id())
        .map(|edge| read(graph, state, region, edge))
        .collect();
    judge(node.join(), &states)
}

/// Returns the state of `edge` under the tag of `region`, from what it reads there (foundations §2.1): it is taken where it reads the token that made the tag, since the start refuses its guard; it is not taken where it reads nothing; and it has the state that [`edge_state`] gives it where it reads a firing, or none while that firing has not settled.
fn read(graph: &Graph, state: &State, region: &Region<'_>, edge: &Edge) -> Option<EdgeState> {
    let firing = match region.read(graph.node(edge.from())?) {
        ReadUnder::Token => return Some(EdgeState::Taken),
        ReadUnder::Nothing => return Some(EdgeState::NotTaken),
        ReadUnder::Firing(firing) => firing,
    };
    let source = state.firings.get(&firing)?;
    let error = Name::error();
    let error_edge = if graph.out_edges(edge.from(), &error).next().is_some() {
        ErrorEdge::Present
    } else {
        ErrorEdge::Absent
    };
    let active = match source {
        Reached::Succeeded { ports } => ports.contains(edge.port()),
        Reached::Pending
        | Reached::Running
        | Reached::Failed { error: _ }
        | Reached::Skipped
        | Reached::UpstreamFailed
        | Reached::Cancelled => false,
    };
    let port = if *edge.port() == error {
        Port::Error
    } else if active {
        Port::Active(error_edge)
    } else {
        Port::Inactive(error_edge)
    };
    // The start refuses every edge's guard, so an edge here has none, and an edge with no guard is given one that holds.
    match edge_state(source.phase(), port, || Ok::<_, Infallible>(true)) {
        Ok(state) => state,
        Err(never) => match never {},
    }
}
