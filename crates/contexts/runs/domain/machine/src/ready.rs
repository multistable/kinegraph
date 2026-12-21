// SPDX-License-Identifier: Apache-2.0
//! What a step fires once its occurrence is taken in: every node that has become ready, and every node that those firings make ready, until no node is ready without another occurrence (foundations, statement 6).

use std::collections::BTreeSet;
use std::convert::Infallible;

use check::{Edge, Graph, Node, Shape};
use graphs::Name;
use runs::{Firing, Phase, Reached, State, Token, TokenId};
use serde_json::{Map, Value};

use crate::start::main;
use crate::{EdgeState, ErrorEdge, Judgment, Port, edge_state, judge, root_tag};

/// Fires each node under the root tag whose firing is pending and whose join can judge, pass after pass over the nodes in the document's order, until a pass settles none.
///
/// A join that is satisfied fires its node, which a transform settles at once; one that is not settles it as skipped or as upstream failed (foundations §2.2). A node of a shape that this build does not fire stays pending: the start refuses a graph that holds one, so none is met here.
pub(crate) fn fire_ready(graph: &Graph, state: &mut State) {
    let root = root_tag();
    loop {
        let mut settled = false;
        for node in graph.nodes() {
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
                    Shape::Transform => {
                        state.tokens.push(Token {
                            id: TokenId::Firing,
                            node: node.id().clone(),
                            port: main(),
                            tag: root.clone(),
                            payload: transformed(node),
                        });
                        Reached::Succeeded {
                            active: BTreeSet::from([main()]),
                        }
                    }
                    // A trigger settles at the start, and the start refuses a choice and a wait.
                    Shape::Trigger | Shape::Choice | Shape::Wait => continue,
                },
                Judgment::Skipped => Reached::Skipped,
                Judgment::UpstreamFailed => Reached::UpstreamFailed,
            };
            state.firings.insert(firing, reached);
            settled = true;
        }
        if !settled {
            return;
        }
    }
}

/// Returns what a transform emits on `main`: an object whose one key, `value`, holds its literal value, or no key where it gives none (kinds §2).
fn transformed(node: &Node) -> Value {
    let value = node.with().and_then(|with| with.get("value"));
    Value::Object(
        value
            .map(|value| ("value".to_owned(), value.clone()))
            .into_iter()
            .collect::<Map<_, _>>(),
    )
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
    let error = Name("error".to_owned());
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
