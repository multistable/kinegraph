// SPDX-License-Identifier: Apache-2.0
//! Why an occurrence was not applied, and what a graph holds that this build does not carry out yet.
//!
//! What a build does not carry out is refused once, at a run's start, and whole: [`apply`](crate::apply) of a `started` walks the graph and names each such thing before any state exists. A state that exists was started by the same build, so no later step meets one, and the step never takes one for something else: a guard is never read as true, nor an expression as a literal. The set is a limit of this build, not of a page: it only shrinks, and it is gone once everything is built.

use std::fmt;

use check::{Choice, DurationSeconds, Effect, Formed, Graph, Guard, Shape};
use graphs::{ErrorType, Exhausted, Name};
use pointer::Pointer;
use serde_json::Value;

use crate::values::configuration::configuration_position;
use crate::values::guard::case_position;
use crate::values::reading::{Reader, readable, unread, unread_path};
use crate::values::{Written, expressions, output, parse, transform_value};
use crate::violation;

/// Why an occurrence was not applied (machine §1). A later build, which takes occurrences that this one does not carry out, adds a case for one that reaches a run that has not ended; this build takes no such occurrence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotApplied {
    /// The graph holds what this build does not carry out: each such thing, node by node in the document's order and last the output, as the start walks the graph. A start gives it, and a later step gives it only where a schema of an effect's kind is one that the validator cannot read, which the start refuses.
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
    /// A position that holds an object with the key `$expr` whose text this build does not read: one that is no expression (document §4); or an expression in which `JSONata` reads none, that is past its bound, or that writes what an expression may not (document §4, §7, items 10 and 12). The check refuses each such expression before a graph is made, so no checked graph meets this case; it stays while the machine reads a value as the document writes it.
    Unread {
        /// Where it stands: a JSON Pointer into the document.
        position: Pointer,
    },
    /// An expression, or a path that a predicate tests, that names by its keys what its reader is given no value of in this build (document §4, types §2.2): a source that it may not read, `secrets` by any, `event` by any but a trigger's `input_mapping`, and every other by a mapping, a node that is not before it, or a field that a node's source or the run's does not have; and, in the output, `now`, `run` and `space`. An index between the keys is passed over, since an index into an object reads it as a list of one. A read made through the whole of what the expression reads from, as `$lookup($, "secrets")`, names nothing by its keys: it is evaluated over exactly the sources that its reader is given, and gives no value where it reaches what is not there.
    Source {
        /// Where the expression, or the guard that tests the path, stands: a JSON Pointer into the document.
        position: Pointer,
        /// What the read names, as a path, up to the key that names what is not given: as `secrets`, `steps.later` or `run.deep`.
        source: String,
    },
    /// An effect whose node or kind says `exhausted: hold` (document §2): a held firing comes with the hold's own change.
    Hold {
        /// The node.
        node: Name,
    },
    /// A schema that an effect's kind states and that the validator cannot read, as one in a draft that it does not read, or with a reference that does not resolve inside it (types §2.5). The check judges that of `config` alone so far; once it judges it of every schema of a kind, it refuses such a kind, and this case goes.
    Schema {
        /// The node.
        node: Name,
        /// Which of its kind's schemas.
        schema: KindSchema,
    },
}

/// A schema that an effect's kind states (manifest §2, §3, errors §4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KindSchema {
    /// `config`, which the configuration is validated against. A checked graph gives no `config` that the validator cannot read, since the check refuses one; the case is here because the machine still builds a validator of its own for `config`.
    Config,
    /// The schema of `main`, which a result is validated against.
    Main,
    /// The schema of the `details` of a failure that the kind states.
    Details {
        /// The failure's error type.
        error_type: ErrorType,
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
            Self::Hold { node } => {
                write!(formatter, "`exhausted: hold` of the node `{}`", node.0)
            }
            Self::Schema { node, schema } => match schema {
                KindSchema::Config => write!(
                    formatter,
                    "the `config` of the kind of the node `{}`, which is not read",
                    node.0
                ),
                KindSchema::Main => write!(
                    formatter,
                    "the schema of `main` of the node `{}`, which is not read",
                    node.0
                ),
                KindSchema::Details { error_type } => write!(
                    formatter,
                    "the schema of the `details` of `{}` of the kind of the node `{}`, which is not read",
                    error_type.0, node.0
                ),
            },
        }
    }
}

/// Returns nothing where this build carries out all that `graph` holds, or each thing that it does not, node by node in the document's order: each node's own, then the guards of the edges that enter it, and last the output. Of a trigger's `input_mapping`, whose reads may name `event` alone, of a transform's value and of the output, the expressions come with an object's members by their keys, since the graph keeps no order in which they were written, and a list's items in their order; of a choice, its cases' guards in their order; of an effect, the expressions of its configuration by their fields' names, for the same reason, and within a field as a mapping's do, then `exhausted: hold`, then its kind's schemas.
pub(crate) fn carried_out(graph: &Graph) -> Result<(), NotApplied> {
    let mut things = Vec::new();
    for (place, node) in graph.nodes().iter().enumerate() {
        let id = node.id();
        match node.shape() {
            Shape::Trigger(trigger) => {
                if let Some(mapping) = trigger.input_mapping() {
                    let at = configuration_position(place, "input_mapping");
                    things.extend(formed_things(graph, mapping, &at, Reader::Mapping));
                }
            }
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
            Shape::Effect(effect) => things.extend(effect_things(graph, place, id, effect)),
            Shape::Choice(choice) => things.extend(choice_things(graph, place, id, choice)),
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
                position: case_position(place, index),
                source,
            })
        })
        .collect()
}

/// Returns what the effect `effect` of the node `id`, at `place` in the document's `nodes`, holds that this build does not carry out: each expression of its configuration whose reads name what the node is given no value of, by the fields' names; `exhausted: hold`; and each of its kind's schemas that the validator cannot read, `config`, then `main`, then the `details` of each stated failure by its error type.
fn effect_things(graph: &Graph, place: usize, id: &Name, effect: &Effect) -> Vec<NotCarriedOut> {
    let mut things: Vec<NotCarriedOut> = (effect.configuration().iter())
        .flat_map(|(field, formed)| {
            let at = configuration_position(place, field);
            formed_things(graph, formed, &at, Reader::Node(id))
        })
        .collect();
    match effect.retry().exhausted() {
        Exhausted::Fail => {}
        Exhausted::Hold => things.push(NotCarriedOut::Hold { node: id.clone() }),
    }
    let details = (effect.failures().iter()).filter_map(|(error_type, stated)| {
        stated.details.as_ref().map(|details| {
            (
                KindSchema::Details {
                    error_type: error_type.clone(),
                },
                details,
            )
        })
    });
    let schemas = [
        (KindSchema::Config, effect.config_schema()),
        (KindSchema::Main, effect.main_schema()),
    ]
    .into_iter()
    .chain(details);
    things.extend(
        schemas
            .filter(|(_, schema)| !violation::is_read(schema))
            .map(|(schema, _)| NotCarriedOut::Schema {
                node: id.clone(),
                schema,
            }),
    );
    things
}

/// Returns each expression of `formed`, a value that the check gave a form and that stands at `at`, whose reads name what `reader` is given no value of: a literal has none; an expression is named at `at`, by its first such read; and an object or a list as [`unread_in`] names those in it.
fn formed_things(
    graph: &Graph,
    formed: &Formed,
    at: &Pointer,
    reader: Reader<'_>,
) -> Vec<NotCarriedOut> {
    match formed {
        Formed::Literal(_) => Vec::new(),
        Formed::Expression(expression) => {
            let nodes = readable(graph, reader);
            (unread(expression.parsed(), reader, &nodes))
                .map(|source| NotCarriedOut::Source {
                    position: at.clone(),
                    source,
                })
                .into_iter()
                .collect()
        }
        // The check gives a field an object or a list where a literal part stands beside an expression in it. Such a value is read as a transform's value is, through the value as written, each read in it at its own position.
        Formed::Object(_) | Formed::List(_) => unread_in(graph, &formed.written(), at, reader),
    }
}

/// Returns why the expression whose text is `text`, at `position`, is not carried out for `reader`, which may read `nodes`: its text is not read, or a read of it names what `reader` is given no value of; or none where it is carried out.
fn read(
    text: &str,
    position: Pointer,
    reader: Reader<'_>,
    nodes: &std::collections::BTreeSet<Name>,
) -> Option<NotCarriedOut> {
    let Some(expression) = parse(text) else {
        return Some(NotCarriedOut::Unread { position });
    };
    unread(&expression, reader, nodes).map(|source| NotCarriedOut::Source { position, source })
}

/// Returns each expression of `value`, which stands at `at`, that this build does not read, or whose reads name what `reader` is given no value of, in the order in which the document writes them.
fn unread_in(graph: &Graph, value: &Value, at: &Pointer, reader: Reader<'_>) -> Vec<NotCarriedOut> {
    let nodes = readable(graph, reader);
    expressions(value, at)
        .into_iter()
        .filter_map(|(position, written)| match written {
            Written::Expression(text) => read(text, position, reader, &nodes),
            Written::NoExpression => Some(NotCarriedOut::Unread { position }),
        })
        .collect()
}
