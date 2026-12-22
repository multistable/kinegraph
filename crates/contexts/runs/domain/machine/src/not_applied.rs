// SPDX-License-Identifier: Apache-2.0
//! Why an occurrence was not applied, and what a graph holds that this build does not carry out yet.
//!
//! What a build does not carry out is refused once, at a run's start, and whole: [`apply`](crate::apply) of a `started` walks the graph and names each such thing before any state exists. A state that exists was started by the same build, so no later step meets one, and the step never takes one for something else: a guard is never read as true, nor an expression as a literal. The set is a limit of this build, not of a page: it only shrinks, and it is gone once everything is built.

use std::fmt;

use check::{DurationSeconds, Graph, Shape};
use graphs::{KindName, KindVersion, Name};
use jsonata::Expression;
use pointer::Pointer;
use serde_json::Value;

use crate::reading::{Reader, readable, unread};
use crate::values::{Written, expressions, output, transform_value};

/// Why an occurrence was not applied (machine §1). A later build, which takes occurrences that this one does not carry out, adds a case for one that reaches a run that has not ended; this build takes no such occurrence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotApplied {
    /// A run was to start from a graph that holds what this build does not carry out: each such thing, in the document's order.
    NotCarriedOut(Vec<NotCarriedOut>),
    /// The occurrence is not a start, and the run has not started.
    NoRun,
    /// The state is of a run that started from another revision.
    OtherRevision,
    /// The start names a node that is not one of the graph's triggers. The start's judgment keeps such a start from reaching a step once it is built; a step stays total meanwhile, since an occurrence is data that a runner recorded.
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
    /// A node of a kind that this build does not fire, a choice or an effect, named as the document writes it.
    Kind {
        /// The node.
        node: Name,
        /// Its kind.
        kind: KindName,
        /// The kind's version.
        version: KindVersion,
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
    /// A position that holds an object with the key `$expr` whose text this build does not read: one that is no expression (document §4); or an expression in which `JSONata` reads none, that is past its bound, or that writes what an expression may not (document §4, §7, items 10 and 12). The check keeps an expression as written in this build, so the start refuses each that the check is to refuse.
    Unread {
        /// Where it stands: a JSON Pointer into the document.
        position: Pointer,
    },
    /// An expression that names by its keys what its reader is given no value of in this build (document §4, types §2.2): a source that it may not read, `secrets` and `event` among them, a node that is not before it, or a field that a node's source or the run's does not have; and, in the output, `now`, `run` and `space`. An index between the keys is passed over, since an index into an object reads it as a list of one. A read made through the whole of what the expression reads from, as `$lookup($, "secrets")`, names nothing by its keys: it is evaluated over exactly the sources that its reader is given, and gives no value where it reaches what is not there.
    Source {
        /// Where the expression stands: a JSON Pointer into the document.
        position: Pointer,
        /// What the read names, as a path, up to the key that names what is not given: as `secrets`, `steps.later` or `run.deep`.
        source: String,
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
            Self::Kind {
                node,
                kind,
                version,
            } => write!(
                formatter,
                "the node `{}`, of the kind `{}@{}`",
                node.0, kind.0, version.0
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
            Self::Unread { position } => {
                write!(
                    formatter,
                    "the expression at `{position}`, which is not read"
                )
            }
            Self::Source { position, source } => write!(
                formatter,
                "the expression at `{position}`, which reads `{source}`"
            ),
        }
    }
}

/// Returns nothing where this build carries out all that `graph` holds, or each thing that it does not, in the document's order: each node's own, then the guards of the edges that enter it, and last the output; of a value, its expressions in the order in which the document writes them.
pub(crate) fn carried_out(graph: &Graph) -> Result<(), NotApplied> {
    let mut things = Vec::new();
    for (place, node) in graph.nodes().iter().enumerate() {
        let id = node.id();
        match node.shape() {
            Shape::Trigger(_) => {}
            Shape::Transform(transform) => {
                things.extend(unread_in(
                    graph,
                    &transform.value().written(),
                    &transform_value(place),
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
            Shape::Choice(_) | Shape::Effect(_) => {
                things.push(NotCarriedOut::Kind {
                    node: id.clone(),
                    kind: node.kind().clone(),
                    version: node.version().clone(),
                });
            }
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
    if let Some(written) = graph.output() {
        things.extend(unread_in(
            graph,
            &written.written(),
            &output(),
            Reader::Output,
        ));
    }
    if things.is_empty() {
        Ok(())
    } else {
        Err(NotApplied::NotCarriedOut(things))
    }
}

/// Returns each expression of `value`, which stands at `at`, that this build does not read, or whose reads name what `reader` is given no value of, in the order in which the document writes them.
fn unread_in(graph: &Graph, value: &Value, at: &Pointer, reader: Reader<'_>) -> Vec<NotCarriedOut> {
    let nodes = readable(graph, reader);
    expressions(value, at)
        .into_iter()
        .filter_map(|(position, written)| {
            let text = match written {
                Written::Expression(text) => text,
                Written::NoExpression => return Some(NotCarriedOut::Unread { position }),
            };
            let Ok(expression) = Expression::parse(
                text,
                jsonata::Bounds {
                    characters: graphs::bounds::MOST_EXPRESSION_CHARACTERS,
                    depth: graphs::bounds::MOST_EXPRESSION_DEPTH,
                },
            ) else {
                return Some(NotCarriedOut::Unread { position });
            };
            unread(&expression, reader, &nodes)
                .map(|source| NotCarriedOut::Source { position, source })
        })
        .collect()
}
