// SPDX-License-Identifier: Apache-2.0
//! What a step fires once its occurrence is taken in: every node that has become ready, and every node that those firings make ready, until no node is ready without another occurrence (foundations, statement 6).

use std::collections::BTreeSet;
use std::convert::Infallible;
use std::num::NonZeroU32;
use std::time::Duration;

use check::{DurationSeconds, Edge, Graph, Node, Shape, Wait};
use graphs::Name;
use runs::state::TokenId;
use runs::{Command, Firing, Instant, OpenTimer, Phase, Reached, State, TimerName, Token};
use serde_json::json;

use crate::attempts::{Begun, first_attempt};
use crate::not_applied::NotApplied;
use crate::phase::advance;
use crate::values::reading::node_sources;
use crate::values::{resolve, transform_value};
use crate::{EdgeState, ErrorEdge, Judgment, Port, edge_state, errors, judge, root_tag, timer_key};

/// Fires each node under the root tag whose firing is pending and whose join can judge, pass after pass over the nodes in the document's order, until a pass moves none; returns the commands that the firings ask for.
///
/// A join that is satisfied fires its node: a transform settles at once, and emits on `main` an object whose one key, `value`, holds what its value gives, left out where it gives none; or fails, with `expression.failed`, where an expression of its value fails as it runs (kinds §2). A wait sets its timer, to `now` and its `duration_seconds` more, and runs until the timer fires (kinds §4, machine §5.2). A join that is not satisfied settles its node as skipped or as upstream failed (foundations §2.2). A node of a shape that this build does not fire stays pending: the start refuses a graph that holds one, so none is met here.
///
/// An effect starts its first attempt, through [`first_attempt`], and runs until an attempt settles; or fails at once where its configuration cannot be worked out or does not pass (machine §5.2).
///
/// The commands come in the order of the document's nodes, whichever pass made each node ready (machine §6, item 4): each node fires once under the root tag, so its place in the document orders them.
///
/// # Errors
///
/// Returns [`NotApplied::NotCarriedOut`] where an effect's `config` is a schema that the validator cannot read, which the start refuses, so it is never met.
pub(crate) fn fire_ready(
    graph: &Graph,
    state: &mut State,
    now: Instant,
) -> Result<Vec<Command>, NotApplied> {
    let root = root_tag();
    let mut asked: Vec<(usize, Command)> = Vec::new();
    loop {
        let mut moved = false;
        for (place, node) in graph.nodes().iter().enumerate() {
            let firing = Firing {
                node: node.id().clone(),
                tag: root.clone(),
            };
            if state.firings.get(&firing).map(Reached::phase) != Some(Phase::Pending) {
                continue;
            }
            let Some(judgment) = judgment(graph, state, node) else {
                continue;
            };
            let reached = match judgment {
                Judgment::Satisfied => match node.shape() {
                    Shape::Transform(transform) => {
                        let data = node_sources(graph, state, node.id(), now);
                        match resolve(&transform.value().written(), &transform_value(place), &data)
                        {
                            Ok(value) => {
                                state.tokens.push(Token {
                                    id: TokenId::Firing,
                                    node: node.id().clone(),
                                    port: Name::main(),
                                    tag: root.clone(),
                                    payload: value
                                        .map_or_else(|| json!({}), |value| json!({"value": value})),
                                });
                                Reached::Succeeded {
                                    active: BTreeSet::from([Name::main()]),
                                }
                            }
                            Err(failed) => Reached::Failed {
                                error: errors::expression_failed(&failed.position),
                            },
                        }
                    }
                    Shape::Wait(wait) => {
                        let Some(command) = set_timer(state, &firing, wait, now) else {
                            continue;
                        };
                        asked.push((place, command));
                        Reached::Running
                    }
                    Shape::Effect(effect) => {
                        match first_attempt(graph, state, place, node, effect, &firing, now)? {
                            Begun::Asked(command) => {
                                asked.push((place, command));
                                Reached::Running
                            }
                            Begun::Failed(error) => Reached::Failed { error },
                        }
                    }
                    // A trigger settles at the start, and the start refuses a choice.
                    Shape::Trigger(_) | Shape::Choice(_) => {
                        continue;
                    }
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
            return Ok(asked.into_iter().map(|(_, command)| command).collect());
        }
    }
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

/// Returns what the node's join comes to over its in-edges under the root tag, or none while one of them has no state.
fn judgment(graph: &Graph, state: &State, node: &Node) -> Option<Judgment> {
    let states: Vec<Option<EdgeState>> = graph
        .in_edges(node.id())
        .map(|edge| read(graph, state, edge))
        .collect();
    judge(node.join(), &states)
}

/// Returns the state of `edge` under the root tag, from the firing that it reads, or none while that firing has not settled.
fn read(graph: &Graph, state: &State, edge: &Edge) -> Option<EdgeState> {
    let source = state.firings.get(&Firing {
        node: edge.from().clone(),
        tag: root_tag(),
    })?;
    let error = Name::error();
    let error_edge = if graph.out_edges(edge.from(), &error).next().is_some() {
        ErrorEdge::Present
    } else {
        ErrorEdge::Absent
    };
    let active = match source {
        Reached::Succeeded { active } => active.contains(edge.port()),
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
