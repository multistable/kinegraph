// SPDX-License-Identifier: Apache-2.0
//! Why an occurrence was not applied, and what a graph holds that this build does not carry out yet.
//!
//! What a build does not carry out is refused once, at a run's start, and whole: [`apply`](crate::apply) of a `started` walks the graph and names each such thing before any state exists. A state that exists was started by the same build, so no later step meets one, and the step never takes one for something else: a guard is never read as true, nor an expression as a literal. The set is a limit of this build, not of a page: it is gone once everything is built.

use std::collections::BTreeSet;
use std::fmt;

use check::{Choice, DurationSeconds, Effect, Formed, Graph, Guard, Manifested, Shape, positions};
use graphs::{Exhausted, Name};
use pointer::Pointer;

use crate::values::reading::{Reader, readable, unread, unread_path};

/// Why an occurrence was not applied (machine §1). A later build, which takes occurrences that this one does not carry out, adds a case for one that reaches a run that has not ended; this build takes no such occurrence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotApplied {
    /// The graph holds what this build does not carry out: each such thing, node by node in the document's order and last the output, as the start walks the graph. A start alone gives it.
    NotCarriedOut(Vec<NotCarriedOut>),
    /// The occurrence is not a start, and the run has not started.
    NoRun,
    /// The state is of a run that started from another revision.
    OtherRevision,
    /// The start names a node that is not one of the graph's triggers. [`judge_start`](crate::judge_start) refuses such a start at `workflow` before it is recorded; a step stays total, since an occurrence is data that a runner recorded.
    NotATrigger {
        /// The node that the start names.
        node: Name,
    },
}

/// One thing that a graph holds and that this build does not carry out, named by its place: a node and a field, an edge, or the document's output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotCarriedOut {
    /// A node's own guard (foundations §2.2).
    Guard {
        /// The node.
        node: Name,
    },
    /// An edge's guard (foundations §2.2).
    EdgeGuard {
        /// The node that the edge leaves.
        from: Name,
        /// The port that it leaves.
        port: Name,
        /// The node that it enters.
        to: Name,
    },
    /// An expression in a field of a node's configuration (document §4).
    Expression {
        /// The node.
        node: Name,
        /// The field under `with` that holds the expression.
        field: ExpressionField,
    },
    /// A transform's `value_schema`, which the value is validated against (kinds §2).
    ValueSchema {
        /// The node.
        node: Name,
    },
    /// An expression, or a path that a predicate tests or a template prints the value at, that names by its keys what its reader is given no value of in this build (document §4, types §2.2): a source that it may not read, `secrets` by any, `event` by any but a trigger's `input_mapping`, and every other by a mapping, a node that is not before it, or a field that a node's source or the run's does not have; and, in the output, `now`, `run` and `space`. An index between the keys is passed over, since an index into an object reads it as a list of one. The check refuses each such read but a secret's, whole, in the configuration of an effect or a mounted process, and each read that takes a value whole and not by the key of a source (document §4, §7 items 11, 14 and 15), so that secret's read is the one of a checked graph that this names.
    Source {
        /// Where the expression, or the guard or the template that holds the path, stands: a JSON Pointer into the document.
        position: Pointer,
        /// What the read names, as a path, up to the key that names what is not given: as `secrets`, `steps.later` or `run.deep`.
        source: String,
    },
    /// The work of a mounted process one of whose ports does not close (manifest §3): this build carries such work out where each port of its kind closes, so that its first emission ends its firing.
    Mounted {
        /// The node.
        node: Name,
        /// The port that does not close.
        port: Name,
    },
    /// A receive, whose messages a run would admit, each a token with a tag of its own (foundations §2.5, kinds §5).
    Receive {
        /// The node.
        node: Name,
    },
    /// An effect whose node or kind says `exhausted: hold` (document §2): a held firing comes with the hold's own change.
    Hold {
        /// The node.
        node: Name,
    },
}

/// A field of a node's configuration that can hold an expression, of the fields that this build knows (document §4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExpressionField {
    /// A wait's `duration_seconds` (kinds §4).
    DurationSeconds,
}

impl fmt::Display for NotApplied {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotCarriedOut(things) => {
                formatter.write_str("The run is not started, since its graph holds what this build does not carry out: ")?;
                for (index, thing) in things.iter().enumerate() {
                    if index > 0 {
                        formatter.write_str("; ")?;
                    }
                    write!(formatter, "{thing}")?;
                }
                formatter.write_str(".")
            }
            Self::NoRun => {
                formatter.write_str("The run has not started, and the occurrence is not a start.")
            }
            Self::OtherRevision => {
                formatter.write_str("The state is of a run that started from another revision.")
            }
            Self::NotATrigger { node } => write!(
                formatter,
                "The start names `{}`, which is not one of the graph's triggers.",
                node.0
            ),
        }
    }
}

impl std::error::Error for NotApplied {}

impl fmt::Display for NotCarriedOut {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Guard { node } => write!(formatter, "the guard of the node `{}`", node.0),
            Self::EdgeGuard { from, port, to } => write!(
                formatter,
                "the guard of the edge from `{}` on `{}` to `{}`",
                from.0, port.0, to.0
            ),
            Self::Expression { node, field } => {
                let field = match field {
                    ExpressionField::DurationSeconds => "duration_seconds",
                };
                write!(
                    formatter,
                    "the expression in `{field}` of the node `{}`",
                    node.0
                )
            }
            Self::ValueSchema { node } => {
                write!(formatter, "the `value_schema` of the node `{}`", node.0)
            }
            Self::Source { position, source } => write!(
                formatter,
                "the expression at `{position}`, which reads `{source}`"
            ),
            Self::Mounted { node, port } => write!(
                formatter,
                "the mounted work of the node `{}`, whose port `{}` does not close",
                node.0, port.0
            ),
            Self::Receive { node } => {
                write!(formatter, "the receive of the node `{}`", node.0)
            }
            Self::Hold { node } => {
                write!(formatter, "`exhausted: hold` of the node `{}`", node.0)
            }
        }
    }
}

/// Returns nothing where this build carries out all that `graph` holds, or each thing that it does not, node by node in the document's order: each node's own, then the guards of the edges that enter it, and last the output. Of a trigger's `input_mapping`, whose reads may name `event` alone, of a transform's value and of the output, the expressions come with an object's members by their keys, since the graph keeps no order in which they were written, and a list's items in their order; of a choice, its cases' guards in their order; of an effect, the expressions and the templates of its configuration by their fields' names, for the same reason, and within a field the expressions and then the templates, each in the order of a mapping's expressions, then `exhausted: hold`; of a mounted process, its work, for each port that does not close, by the ports' names, then the expressions and the templates of its configuration as an effect's; of a receive, itself.
pub(crate) fn carried_out(graph: &Graph) -> Result<(), NotApplied> {
    let mut things = Vec::new();
    for (place, node) in graph.nodes().iter().enumerate() {
        let id = node.id();
        match node.shape() {
            Shape::Trigger(trigger) => {
                if let Some(mapping) = trigger.input_mapping() {
                    let at = positions::field(place, "input_mapping");
                    things.extend(formed_things(graph, mapping, &at, Reader::Mapping));
                }
            }
            Shape::Transform(transform) => {
                things.extend(formed_things(
                    graph,
                    transform.value(),
                    &positions::transform_value(place),
                    Reader::Node(id),
                ));
                if transform.value_schema().is_some() {
                    things.push(NotCarriedOut::ValueSchema { node: id.clone() });
                }
            }
            Shape::Wait(wait) => match wait.duration_seconds() {
                DurationSeconds::Literal(_) => {}
                DurationSeconds::Expression(_) => things.push(NotCarriedOut::Expression {
                    node: id.clone(),
                    field: ExpressionField::DurationSeconds,
                }),
            },
            Shape::Effect(effect) => things.extend(effect_things(graph, place, id, effect)),
            Shape::Mounted(mounted) => {
                things.extend(
                    (mounted.ports().iter())
                        .filter(|(_, port)| !port.closes())
                        .map(|(port, _)| NotCarriedOut::Mounted {
                            node: id.clone(),
                            port: port.clone(),
                        }),
                );
                things.extend(configured_things(graph, place, id, mounted.manifested()));
            }
            Shape::Choice(choice) => things.extend(choice_things(graph, place, id, choice)),
            Shape::Receive(_) => things.push(NotCarriedOut::Receive { node: id.clone() }),
        }
        if node.when().is_some() {
            things.push(NotCarriedOut::Guard { node: id.clone() });
        }
        for edge in graph.in_edges(id) {
            if edge.when().is_some() {
                things.push(NotCarriedOut::EdgeGuard {
                    from: edge.from().clone(),
                    port: edge.port().clone(),
                    to: edge.to().clone(),
                });
            }
        }
    }
    if let Some(formed) = graph.output() {
        things.extend(formed_things(
            graph,
            formed,
            &positions::output(),
            Reader::Output,
        ));
    }
    if things.is_empty() {
        Ok(())
    } else {
        Err(NotApplied::NotCarriedOut(things))
    }
}

/// Returns what the choice `choice` of the node `id`, at `place` in the document's `nodes`, holds that this build does not carry out: each guard of its cases, in their order, an expression one of whose reads, or a predicate one of whose subjects, names what the node is given no value of, at the guard's position and by the first such read.
fn choice_things(graph: &Graph, place: usize, id: &Name, choice: &Choice) -> Vec<NotCarriedOut> {
    let reader = Reader::Node(id);
    let nodes = readable(graph, reader);
    (choice.cases().iter().enumerate())
        .filter_map(|(index, case)| {
            let source = match case.when() {
                Guard::Expression(expression) => unread(expression.parsed(), reader, &nodes),
                Guard::Predicate(predicate) => (predicate.subjects().into_iter())
                    .find_map(|path| unread_path(path, reader, &nodes)),
            }?;
            Some(NotCarriedOut::Source {
                position: positions::case_guard(place, index),
                source,
            })
        })
        .collect()
}

/// Returns what the effect `effect` of the node `id`, at `place` in the document's `nodes`, holds that this build does not carry out: what its configuration does, as [`configured_things`] says; and `exhausted: hold`.
fn effect_things(graph: &Graph, place: usize, id: &Name, effect: &Effect) -> Vec<NotCarriedOut> {
    let mut things = configured_things(graph, place, id, effect.manifested());
    match effect.retry().exhausted() {
        Exhausted::Fail => {}
        Exhausted::Hold => things.push(NotCarriedOut::Hold { node: id.clone() }),
    }
    things
}

/// Returns each expression and each template of the configuration of `manifested`, that of the node `id`, at `place` in the document's `nodes`, whose reads name what the node is given no value of, by the fields' names.
fn configured_things(
    graph: &Graph,
    place: usize,
    id: &Name,
    manifested: &Manifested,
) -> Vec<NotCarriedOut> {
    (manifested.configuration().iter())
        .flat_map(|(field, formed)| {
            let at = positions::field(place, field);
            formed_things(graph, formed, &at, Reader::Node(id))
        })
        .collect()
}

/// Returns each expression and each template of `formed`, a value by the form that the check gave it, which stands at `at`, one of whose reads names what `reader` is given no value of: a literal has none; an expression is named at `at`, by its first such read, and a template by its first such slot; and each in an object or a list at its own position, an object's members by their keys, as the graph holds them, and a list's items in their order, the expressions before the templates.
fn formed_things(
    graph: &Graph,
    formed: &Formed,
    at: &Pointer,
    reader: Reader<'_>,
) -> Vec<NotCarriedOut> {
    let nodes = readable(graph, reader);
    let mut things = Vec::new();
    unread_in(formed, at, reader, &nodes, &mut things);
    things
}

/// Puts in `things` each expression of `formed`, which stands at `at`, then each template, one of whose reads names what `reader`, which may read `nodes`, is given no value of: an expression at its position, by its first such read, a template at its own, by its first such slot, and each in an object or a list at its own, in that order.
fn unread_in(
    formed: &Formed,
    at: &Pointer,
    reader: Reader<'_>,
    nodes: &BTreeSet<Name>,
    things: &mut Vec<NotCarriedOut>,
) {
    for (at, expression) in formed.expressions(at) {
        things.extend(unread(expression.parsed(), reader, nodes).map(|source| {
            NotCarriedOut::Source {
                position: at.clone(),
                source,
            }
        }));
    }
    for (at, template) in formed.templates(at) {
        let source = (template.slots()).find_map(|path| unread_path(path, reader, nodes));
        things.extend(source.map(|source| NotCarriedOut::Source {
            position: at.clone(),
            source,
        }));
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use check::{Formed, Shape};
    use graphs::Name;
    use pointer::Pointer;
    use serde_json::json;

    use super::{NotCarriedOut, unread_in};
    use crate::values::reading::Reader;

    /// A template one of whose slots names what its reader is given no value of is named at its position, by the first such slot, as an expression is. The check refuses each such slot, so no checked graph brings one here, and the reader is changed in its place.
    ///
    /// Scenario: the value of a field of an effect after a start, a list of a literal, a template of a slot of `now`, one of `steps.start.output` and one of `run.id`, and an expression of `input`, is looked at for the effect as its reader, which may read `start`; for it, where it may read no node; and for a trigger's mapping, which reads `event` alone.
    ///
    /// Expected behavior:
    /// - the first names nothing;
    /// - the second names the template at its place, by `steps.start`;
    /// - the third names the expression, by `input`, and the template, by `now`, its first slot, each at its place.
    #[test]
    fn a_template_is_named_by_its_first_slot_that_is_not_given() {
        let lock = json!({"lock": 1, "kinds": [{
            "manifest": 1,
            "kind": "shop.tell",
            "version": "1",
            "shape": "effect",
            "description": "Tell a customer.",
            "config": {"type": "object", "additionalProperties": false, "properties": {
                "lines": {"type": ["array", "string"], "x-takes": "template"}
            }},
            "ports": {"main": {"schema": {}}}
        }]});
        let lines =
            json!(["Hi", "{{ now }}{{ steps.start.output }}{{ run.id }}", {"$expr": "input"}]);
        let document = json!({
            "kinegraph": 1,
            "name": "tells",
            "nodes": [
                {"id": "start", "kind": "on_start@1"},
                {"id": "tell", "kind": "shop.tell@1", "with": {"lines": lines}}
            ],
            "edges": [{"from": "start", "to": "tell"}]
        });
        let lock = check::check_lock_file(&check::parse(&lock.to_string(), None).unwrap()).unwrap();
        let graph =
            check::check(&check::parse(&document.to_string(), None).unwrap(), &lock).unwrap();
        let tell = Name("tell".to_owned());
        let Shape::Effect(effect) = graph.node(&tell).unwrap().shape() else {
            panic!("an effect");
        };
        let lines: &Formed = &effect.manifested().configuration()["lines"];
        let at: Pointer = "/lines".parse().unwrap();
        let named = |reader, nodes: &[&str]| {
            let nodes: BTreeSet<_> = nodes.iter().map(|id| Name((*id).to_owned())).collect();
            let mut things = Vec::new();
            unread_in(lines, &at, reader, &nodes, &mut things);
            things
        };
        let source = |index, source: &str| NotCarriedOut::Source {
            position: at.index(index),
            source: source.to_owned(),
        };
        assert_eq!(named(Reader::Node(&tell), &["start"]), []);
        assert_eq!(named(Reader::Node(&tell), &[]), [source(1, "steps.start")]);
        assert_eq!(
            named(Reader::Mapping, &[]),
            [source(2, "input"), source(1, "now")]
        );
    }
}
