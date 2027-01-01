// SPDX-License-Identifier: Apache-2.0
//! What an expression reads (document §4): the sources that its reader is given, built in one place for every expression that a run, or the judging of its start, works out, and the reads that name by their keys what this build gives no value of, which `apply` of a `started` refuses, whole, as not carried out. The check refuses each such read but that of a secret, whole, in the configuration of an effect or a mounted process (document §4, §7 items 11 and 14), so that read is the one that a checked graph brings here.
//!
//! A node's expressions read `input`, `steps.<id>` of each node before it, `now`, `run` and `space`; the output reads `input` and `steps.<id>` of each node of the root region (document §6, types §2.2); and a trigger's `input_mapping` reads `event` alone (document §5). `secrets` is read by no expression that this build works out, since a secret is read only where the work is done outside the machine, and `event` by none but a trigger's `input_mapping`, since a trigger's `key` is worked out by no trigger of this build (document §4). So an expression is given every source that it may read. That it reads no other is the check's to refuse (document §4, §7 items 14 and 15): every read of a checked graph names by its keys a source that its reader may read, and what that source holds, but a secret's, whole, in the configuration of an effect or a mounted process; so no checked graph can tell what a reader is given beyond what it names, and that a node is given no node but those before it is held by `a_node_is_given_of_steps_the_nodes_before_it_alone`, and that the output is given none of a receive's region by `the_output_is_given_of_steps_the_nodes_of_the_root_region_alone`, both below.

use std::collections::{BTreeMap, BTreeSet};

use check::{Graph, NODE_FIELDS, RUN_FIELDS};
use graphs::Name;
use jsonata::{Expression, Path, Step};
use runs::{Instant, Reached, State};
use serde_json::{Map, Value, json};

use crate::regions::{ReadUnder, Region};

/// What reads: an expression of a node, or the document's output.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Reader<'r> {
    /// An expression of the node with this id.
    Node(&'r Name),
    /// The document's output, worked out as the run completes (document §6).
    Output,
    /// A trigger's `input_mapping`, worked out as the run starts (document §5). It reads `event` alone, and no node.
    Mapping,
}

/// Returns the nodes that `reader` may read, each with the ports of which it reads a token, or with none where it reads one on any: of a node's expression, each node from which a path of edges leads to it, its ancestors, with its ports that lead to it (types §2.2, rules 1 and 4); of the output, every node of the root region, by any port; of a mapping, no node.
fn read_by<'g>(
    graph: &'g Graph,
    reader: Reader<'_>,
) -> BTreeMap<&'g Name, Option<BTreeSet<&'g Name>>> {
    match reader {
        Reader::Node(node) => (graph.readable(node).into_iter())
            .map(|(id, ports)| (id, Some(ports)))
            .collect(),
        Reader::Output => (Region::root(graph).nodes()).map(|id| (id, None)).collect(),
        Reader::Mapping => BTreeMap::new(),
    }
}

/// Returns the ids of the nodes that `reader` may read, as [`read_by`] gives them.
pub(crate) fn readable(graph: &Graph, reader: Reader<'_>) -> BTreeSet<Name> {
    read_by(graph, reader).into_keys().cloned().collect()
}

/// Returns the first read of `expression`, in the order of its tree, that `reader` is given no value of in this build, written as a path up to the key that names what is not given; or none where it is given each. `nodes` are the nodes that `reader` may read, as [`readable`] gives them.
///
/// A read names what is not given where its keys start with one that names no source that the reader may read: `secrets`, by any reader; `event`, by any but a mapping; and every source but `event`, by a mapping; with `steps` and a key that is not the id of a node that it may read; with that and a key that is not a field of a node's source; or with `run` and a key that is not a field of the run. An index between its keys is passed over: an index into an object reads the object as a list of one. A read with no key, or that stops at `steps` or at a node, names nothing here. Of a checked graph, this finds a secret's read alone, whole, in the configuration of an effect or a mounted process: the check refuses each other read that it names, and each read that names nothing here (document §4, §7 items 14 and 15).
pub(crate) fn unread(
    expression: &Expression,
    reader: Reader<'_>,
    nodes: &BTreeSet<Name>,
) -> Option<String> {
    (expression.reads().into_iter())
        .find_map(|read| not_given(read.within().chain(read.steps()), reader, nodes))
}

/// Returns what the path `path`, a predicate's subject or a template's slot, names that `reader` is given no value of, as [`unread`] says of a read; or none where it is given.
pub(crate) fn unread_path(
    path: &Path,
    reader: Reader<'_>,
    nodes: &BTreeSet<Name>,
) -> Option<String> {
    not_given(path.steps().iter(), reader, nodes)
}

/// Returns what the read whose steps are `steps` names that `reader`, which may read `nodes`, is given no value of, up to the key that names it, as [`unread`] says; or none where it is given.
fn not_given<'s>(
    steps: impl Iterator<Item = &'s Step>,
    reader: Reader<'_>,
    nodes: &BTreeSet<Name>,
) -> Option<String> {
    let mut keys = steps.filter_map(|step| match step {
        Step::Key(key) => Some(key.as_str()),
        Step::Index(_) => None,
    });
    let source = keys.next()?;
    let given =
        |field: Option<&str>, fields: &[&str]| field.is_none_or(|field| fields.contains(&field));
    match (source, reader) {
        ("input", Reader::Node(_) | Reader::Output)
        | ("now" | "space", Reader::Node(_))
        | ("event", Reader::Mapping) => None,
        ("steps", Reader::Node(_) | Reader::Output) => match keys.next() {
            Some(id) if !nodes.contains(&Name(id.to_owned())) => Some(format!("steps.{id}")),
            Some(id) => {
                let field = keys.next();
                (!given(field, &NODE_FIELDS))
                    .then(|| format!("steps.{id}.{}", field.unwrap_or_default()))
            }
            None => None,
        },
        ("run", Reader::Node(_)) => {
            let field = keys.next();
            (!given(field, &RUN_FIELDS)).then(|| format!("run.{}", field.unwrap_or_default()))
        }
        (other, Reader::Node(_) | Reader::Output | Reader::Mapping) => Some(other.to_owned()),
    }
}

/// Returns what an expression or a guard of `node` reads from under the tag of `region`, in the run of `state`, in a step at `now`: an object of each source that it may read, in document §4's order. `input` is the run's input, and `steps` is as [`steps`] gives it; `now` is the time of the step; `run` holds its `id`, the `revision` that it runs, the instant at which it `started_at` and its `depth`, which is 0, since this build starts no run from a call; and `space` is the name of the run's space.
pub(crate) fn node_sources(
    graph: &Graph,
    state: &State,
    region: &Region<'_>,
    node: &Name,
    now: Instant,
) -> Map<String, Value> {
    let run = [
        Some(json!(state.run.0)),
        Some(json!(state.revision.as_str())),
        Some(json!(state.started_at)),
        Some(json!(0)),
    ];
    Map::from_iter([
        ("input".to_owned(), state.input.clone()),
        (
            "steps".to_owned(),
            Value::Object(steps(graph, state, region, Reader::Node(node))),
        ),
        ("now".to_owned(), json!(now)),
        ("run".to_owned(), Value::Object(fields(&RUN_FIELDS, run))),
        ("space".to_owned(), json!(state.space.as_str())),
    ])
}

/// Returns what a trigger's `input_mapping` reads from: an object of `event` alone, the event as it was delivered (document §5). A mapping reads `event` and no other source (document §7, item 14): over this object, a read of another gives no value, and a start whose graph holds such a read is refused whole, as [`unread`] names it of the reader [`Reader::Mapping`].
pub(crate) fn mapping_sources(event: &Value) -> Value {
    json!({"event": event})
}

/// Returns what the output reads from in the run of `state`, under the root tag alone (types §2.2, rule 4): an object of `input`, the run's input, and `steps`, as [`steps`] gives it (document §6).
pub(crate) fn output_sources(graph: &Graph, state: &State) -> Value {
    let steps = steps(graph, state, &Region::root(graph), Reader::Output);
    json!({"input": state.input, "steps": steps})
}

/// Returns the source `steps` as `reader` reads it under the tag of `region`, in the run of `state`. It holds, for each node that `reader` may read, in the document's order, an object of the firing that is read under that tag (foundations §2.1), a node of the root region's one firing or, of a node of the tag's region, the one under the same tag: `output`, the payload of the token that the firing emitted, left out where it emitted none; `successful`, `skipped` and `upstream_failed`, whether it settled so; and `error`, the error of a firing that failed, and null of any other (document §4). Of the receive whose token made the tag, which has no firing, `output` is that token's payload, and none of the three is true and `error` is null; and so it is, with no `output`, of a node of which nothing is read under the tag, another receive or a node of another region alone.
///
/// A read of a node gives what it emitted on a port from which a path of edges leads to the reader, and of several such ports the first in the order of the document's edges (types §2.2, rule 4). A port leads to a node's reader where one of its out-edges enters the reader or a node that the reader may read, as [`read_by`] gives them; a token on any other port is not read, so a node that emitted on no port that leads gives no `output`. Nothing is emitted on `error` (foundations §2.3). A node of this build emits on more ports than one only as a choice, the same payload on each port that it made active (kinds §2), so the token read is the first of its firing on a port that leads. No edge enters the output, and the output reads the token of the firing under the root tag, whichever port holds it (types §2.2, rule 4).
fn steps(
    graph: &Graph,
    state: &State,
    region: &Region<'_>,
    reader: Reader<'_>,
) -> Map<String, Value> {
    let nodes = read_by(graph, reader);
    let mut steps = Map::new();
    for node in graph.nodes() {
        let id = node.id();
        let Some(ports) = nodes.get(id) else {
            continue;
        };
        // Of a receive that made the tag, the token under it is the one that made it, and no firing has its key.
        let read = match region.read(node) {
            ReadUnder::Token => Some(region.firing(id)),
            ReadUnder::Firing(firing) => Some(firing),
            ReadUnder::Nothing => None,
        };
        let leads = |port: &Name| (ports.as_ref()).is_none_or(|ports| ports.contains(port));
        let emitted = read.as_ref().and_then(|read| {
            (state.tokens.iter())
                .find(|token| token.node == *id && token.tag == read.tag && leads(&token.port))
        });
        let reached = read.as_ref().and_then(|read| state.firings.get(read));
        let is = |phase: fn(&Reached) -> bool| Value::Bool(reached.is_some_and(phase));
        let error = match reached {
            Some(Reached::Failed { error }) => json!(error),
            Some(
                Reached::Pending
                | Reached::Running
                | Reached::Succeeded { ports: _ }
                | Reached::Skipped
                | Reached::UpstreamFailed
                | Reached::Cancelled,
            )
            | None => Value::Null,
        };
        let source = [
            emitted.map(|token| token.payload.clone()),
            Some(is(|reached| {
                matches!(reached, Reached::Succeeded { ports: _ })
            })),
            Some(is(|reached| matches!(reached, Reached::Skipped))),
            Some(is(|reached| matches!(reached, Reached::UpstreamFailed))),
            Some(error),
        ];
        steps.insert(id.0.clone(), Value::Object(fields(&NODE_FIELDS, source)));
    }
    steps
}

/// Returns the object of `names` with `values`, each by its place: a value that is none leaves its field out.
fn fields<const N: usize>(names: &[&str; N], values: [Option<Value>; N]) -> Map<String, Value> {
    (names.iter().zip(values))
        .filter_map(|(name, value)| value.map(|value| ((*name).to_owned(), value)))
        .collect()
}

/// What a node is given of `steps`, over a run of a graph that the check took.
#[cfg(test)]
mod tests {
    use check::Graph;
    use graphs::Name;
    use runs::{Instant, Occurrence, RunId, Started, State};
    use serde_json::{Value, json};

    use super::{node_sources, output_sources};
    use crate::apply;
    use crate::regions::Region;

    /// Returns the instant at which each run here starts.
    fn now() -> Instant {
        "2026-12-21T09:30:00Z".parse().unwrap()
    }

    /// Returns the graph that the check makes of `document`, and the state of a run of it after its start, from its trigger `start`.
    fn begun(document: &Value) -> (Graph, State) {
        let graph = check::check(
            &check::parse(&document.to_string(), None).unwrap(),
            &check::LockFile::empty(),
        )
        .unwrap();
        let digest = format!("sha256:{}", "a".repeat(64)).parse().unwrap();
        let started = Occurrence::Started(Started {
            run: RunId("r1".to_owned()),
            trigger: Name("start".to_owned()),
            event: json!({}),
            input: json!({}),
            space: "shop".parse().unwrap(),
        });
        let step = apply(&graph, &digest, None, &started, now()).unwrap();
        (graph, step.state)
    }

    /// Returns the ids of the nodes that `steps`, a reader's source, holds, in its order.
    fn given(steps: Option<&Value>) -> Vec<&str> {
        let steps = steps.and_then(Value::as_object).unwrap();
        steps.keys().map(String::as_str).collect()
    }

    /// A node is given, of `steps`, each node from which a path of edges leads to it, and no other (types §2.2, rule 1).
    ///
    /// Scenario: a start, a transform `a` after it and a transform `b` after `a`, and a transform `beside` after the start, from which no edge leads to `b`; the run starts and completes in that step, and what `b` is given is built at its end.
    ///
    /// Expected behavior:
    /// - what `b` is given of `steps` holds `start` and `a`, in the document's order, and no other node.
    #[test]
    fn a_node_is_given_of_steps_the_nodes_before_it_alone() {
        let (graph, state) = begun(&json!({
            "kinegraph": 1,
            "name": "beside",
            "nodes": [
                {"id": "start", "kind": "on_start@1"},
                {"id": "a", "kind": "transform@1", "with": {"value": 1}},
                {"id": "b", "kind": "transform@1", "with": {"value": 2}},
                {"id": "beside", "kind": "transform@1", "with": {"value": 3}}
            ],
            "edges": [
                {"from": "start", "to": "a"},
                {"from": "a", "to": "b"},
                {"from": "start", "to": "beside"}
            ]
        }));
        let root = Region::root(&graph);
        let sources = node_sources(&graph, &state, &root, &Name("b".to_owned()), now());
        assert_eq!(given(sources.get("steps")), ["start", "a"]);
    }

    /// The output is given, of `steps`, each node of the root region, a receive among them, and no node of a receive's region (foundations §2.1, types §2.2).
    ///
    /// Scenario: a start, a receive `asked`, a transform `told` after the receive, and a transform `sent` after the start; the run starts and completes in that step, and what the output is given is built at its end.
    ///
    /// Expected behavior:
    /// - what the output is given of `steps` holds `start`, `asked` and `sent`, in the document's order, and not `told`.
    #[test]
    fn the_output_is_given_of_steps_the_nodes_of_the_root_region_alone() {
        let (graph, state) = begun(&json!({
            "kinegraph": 1,
            "name": "beside",
            "nodes": [
                {"id": "start", "kind": "on_start@1"},
                {"id": "asked", "kind": "receive@1", "with": {"name": "nudge"}},
                {"id": "told", "kind": "transform@1", "with": {"value": 1}},
                {"id": "sent", "kind": "transform@1", "with": {"value": 2}}
            ],
            "edges": [{"from": "asked", "to": "told"}, {"from": "start", "to": "sent"}]
        }));
        let sources = output_sources(&graph, &state);
        assert_eq!(given(sources.get("steps")), ["start", "asked", "sent"]);
    }
}
