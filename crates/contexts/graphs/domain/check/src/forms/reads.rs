// SPDX-License-Identifier: Apache-2.0
//! What each read names, judged where the document's nodes and edges were read (document §4,
//! §5, §6, §7 item 15; types §2.2, rules 1 and 4): each read of an expression, by its keys from
//! the whole of what it reads from, and each path that a predicate tests. A read names a source
//! that its reader may read, and in it what the source holds. `steps` alone is no source, and
//! neither is a node: a read names a node's id at once after `steps`, and one of its fields at
//! once after the id, by a key and by no index. Any other index between the keys is passed over,
//! since an index into an object reads the object as a list of one. What an expression takes
//! whole, and not by the key of a source, is judged in `whole.rs`.
//!
//! | Reader | Where it stands | What it reads |
//! |---|---|---|
//! | a node | its configuration, its guard, a case's guard | `input`, `steps.<id>` of each node from which a path of edges leads to it, `now`, `run`, `space`; a secret, in an effect's configuration alone |
//! | an edge | its guard | as a node, where the node that it leaves is the last before it, read through the edge's port alone |
//! | a trigger's mapping | `input_mapping` | `event` alone (document §7, 14) |
//! | the output | `output` | `input`, and `steps.<id>` of every node (document §6) |
//!
//! A node is read at one of the five fields that document §4 gives it, and the run at one of its
//! four keys. Where only the port `error` of a node leads to the reader, a read of what the node
//! emitted is a mistake, since nothing is emitted on `error`: such a reader reads the node's error
//! (rule 4). A secret is read only as the whole of an expression in an effect's configuration, by
//! a name written as a space's name is (document §7, 11); [`secret`] tells that whole, and a
//! position that takes a secret holds it alone (`takes.rs`). A read's source, and the field
//! or the key that it names there, are judged wherever it stands; that it names a node of the
//! document, where every node's id was read; and that a path of edges leads from that node to
//! its reader, and whether only the port `error` does, where every edge's three fields were
//! read too and each edge's ends name nodes of the document. So an edge that was not read, or
//! is refused for an end, makes no read a mistake, and silences no other finding of one.

use std::collections::{BTreeMap, BTreeSet};

use access::{SecretName, Space};
use graphs::{Name, Rule};
use jsonata::{Gives, Step};
use pointer::Pointer;
use serde_json::Value;

use super::SOURCES;
use super::whole::{self, Alone};
use crate::check::{ReadEdge, ReadNode};
use crate::findings::Findings;
use crate::graph::{DurationSeconds, Formed, Guard, Shape, leading, positions};

/// The fields at which a node is read, in document §4's order: the one statement of their
/// names, by which the check judges a read of a node, and the machine builds a node's record.
pub const NODE_FIELDS: [&str; 5] = [
    "output",
    "successful",
    "skipped",
    "upstream_failed",
    "error",
];

/// The keys of the run, in document §4's order: the one statement of their names, by which the
/// check judges a read of the run, and the machine builds the run's record.
pub const RUN_FIELDS: [&str; 4] = ["id", "revision", "started_at", "depth"];

/// What reads, by which the sources that it may read are told (types §2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reader {
    /// A node, in its configuration or a guard of its own.
    Node,
    /// An edge, in its guard.
    Edge,
    /// A trigger's `input_mapping`.
    Mapping,
    /// The document's output.
    Output,
}

/// Where an expression stands: in an effect's configuration, where the read of a secret, whole,
/// may stand (document §7, 11), or elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stands {
    /// In an effect's configuration.
    Configuration,
    /// Anywhere else.
    Elsewhere,
}

/// A reader, with the document's nodes, where every node's id was read, and the nodes that it
/// may read: by id, whether only the port `error` of each leads to it, where the document's
/// edges were read too.
struct Reading<'d> {
    reader: Reader,
    ids: Option<&'d BTreeSet<&'d Name>>,
    nodes: Option<BTreeMap<&'d Name, bool>>,
}

/// The document's edges, where every edge's three fields were read and each edge's ends name
/// nodes of the document: each as its `from`, its port and its `to`.
struct Links<'d> {
    edges: Vec<(&'d Name, &'d Name, &'d Name)>,
}

/// Adds a finding at each read of `nodes`, `edges` and `output`, read from `document`, that names
/// what its reader may not read, or what is not there to read.
pub(crate) fn judge(
    findings: &mut Findings,
    document: &Value,
    nodes: Option<&[ReadNode]>,
    edges: Option<&[ReadEdge]>,
    output: Option<&Formed>,
) {
    let ids = ids(nodes);
    let ids = ids.as_ref();
    let links = ids.and_then(|ids| links(ids, edges));
    let links = links.as_ref();
    for (place, read) in nodes.unwrap_or_default().iter().enumerate() {
        node_reads(findings, document, place, read, ids, links);
    }
    for edge in edges.unwrap_or_default() {
        let Ok(Some(when)) = &edge.when else {
            continue;
        };
        let through = edge.from.as_ref().zip(edge.port.as_ref());
        let reading = Reading {
            reader: Reader::Edge,
            ids,
            nodes: links
                .zip(through)
                .map(|(links, (from, (port, _)))| readable(links, from, Some(port))),
        };
        guard(findings, document, &edge.at.key("when"), when, &reading);
    }
    if let Some(output) = output {
        let reading = Reading {
            reader: Reader::Output,
            ids,
            nodes: ids.map(|ids| ids.iter().map(|id| (*id, false)).collect()),
        };
        let at = positions::output();
        formed(findings, &at, output, &reading, Stands::Elsewhere);
    }
}

/// Adds a finding at each read of the node `read`, at `place` in `document`, that names what the
/// node or its mapping may not read, or what is not there to read, by the document's `ids` and
/// `links` where they were read.
fn node_reads<'d>(
    findings: &mut Findings,
    document: &Value,
    place: usize,
    read: &ReadNode,
    ids: Option<&'d BTreeSet<&'d Name>>,
    links: Option<&Links<'d>>,
) {
    let Some(node) = &read.node else {
        return;
    };
    let reading = |reader| Reading {
        reader,
        ids,
        nodes: links.map(|links| readable(links, &node.id, None)),
    };
    if let Some(when) = &node.when {
        guard(
            findings,
            document,
            &positions::node(place).key("when"),
            when,
            &reading(Reader::Node),
        );
    }
    match &node.shape {
        Shape::Trigger(trigger) => {
            if let Some(mapping) = &trigger.input_mapping {
                let at = positions::field(place, "input_mapping");
                let reading = reading(Reader::Mapping);
                formed(findings, &at, mapping, &reading, Stands::Elsewhere);
            }
        }
        Shape::Transform(transform) => {
            let reading = reading(Reader::Node);
            formed(
                findings,
                &positions::transform_value(place),
                &transform.value,
                &reading,
                Stands::Elsewhere,
            );
        }
        Shape::Choice(choice) => {
            let reading = reading(Reader::Node);
            for (index, case) in choice.cases.iter().enumerate() {
                let at = positions::case_guard(place, index);
                guard(findings, document, &at, &case.when, &reading);
            }
        }
        Shape::Wait(wait) => match &wait.duration_seconds {
            DurationSeconds::Literal(_) => {}
            DurationSeconds::Expression(expression) => {
                let at = positions::field(place, "duration_seconds");
                let reading = reading(Reader::Node);
                let parsed = expression.parsed();
                self::expression(findings, &at, parsed, &reading, Stands::Elsewhere);
            }
        },
        Shape::Effect(effect) => {
            let reading = reading(Reader::Node);
            for (field, value) in &effect.configuration {
                let at = positions::field(place, field);
                formed(findings, &at, value, &reading, Stands::Configuration);
            }
        }
    }
}

/// Returns the ids of the document's nodes, where every node's id was read; none where one was
/// not.
fn ids(nodes: Option<&[ReadNode]>) -> Option<BTreeSet<&Name>> {
    nodes?.iter().map(|read| read.id.as_ref()).collect()
}

/// Returns the document's edges, where every edge's three fields were read and each edge's two
/// ends are among `ids`, the document's nodes; none where one is not.
fn links<'d>(ids: &BTreeSet<&Name>, edges: Option<&'d [ReadEdge]>) -> Option<Links<'d>> {
    let edges: Vec<(&Name, &Name, &Name)> = edges?
        .iter()
        .map(|edge| {
            Some((
                edge.from.as_ref()?,
                &edge.port.as_ref()?.0,
                edge.to.as_ref()?,
            ))
        })
        .collect::<Option<_>>()?;
    let known = (edges.iter()).all(|(from, _, to)| ids.contains(from) && ids.contains(to));
    known.then_some(Links { edges })
}

/// Returns the nodes that a reader at `last` may read, each with whether only its port `error`
/// leads to the reader. Of a node's reader, `last` is the node, and `through` none: each node
/// that [`leading`] gives. Of an edge's, `last` is the node that it leaves and
/// `through` its port: that node, read through the port alone, and each node from which a path
/// leads to it.
fn readable<'d>(
    links: &Links<'d>,
    last: &'d Name,
    through: Option<&'d Name>,
) -> BTreeMap<&'d Name, bool> {
    let error = Name::error();
    let mut nodes: BTreeMap<&Name, bool> = (leading(&links.edges, last).into_iter())
        .map(|(node, ports)| (node, ports.iter().all(|port| **port == error)))
        .collect();
    if let Some(port) = through {
        nodes.insert(last, *port == error);
    }
    nodes
}

/// Adds a finding at each read of `formed`, at `at`, where it `stands`, that `reading` may not
/// make: of each expression in it, at its own position.
fn formed(
    findings: &mut Findings,
    at: &Pointer,
    formed: &Formed,
    reading: &Reading<'_>,
    stands: Stands,
) {
    for (at, expression) in formed.expressions(at) {
        self::expression(findings, &at, expression.parsed(), reading, stands);
    }
}

/// Adds a finding at each read of `guard`, at `at` in `document`, that `reading` may not make:
/// of an expression, at the guard; of a predicate, at each subject that names it.
fn guard(
    findings: &mut Findings,
    document: &Value,
    at: &Pointer,
    guard: &Guard,
    reading: &Reading<'_>,
) {
    match guard {
        Guard::Expression(expression) => {
            self::expression(
                findings,
                at,
                expression.parsed(),
                reading,
                Stands::Elsewhere,
            );
        }
        Guard::Predicate(predicate) => {
            let written = document.pointer(at.as_str()).unwrap_or(&Value::Null);
            let places = subjects(at, written);
            for (index, path) in predicate.subjects().into_iter().enumerate() {
                if let Some((rule, message)) = named(path.steps().iter(), reading, None) {
                    let place = places.get(index).unwrap_or(at);
                    findings.add(place.clone(), rule, message);
                }
            }
        }
    }
}

/// Returns where each subject of the predicate `written` at `at` stands, in the order in which
/// it is written, as the predicate gives its subjects. It walks the written JSON a second time,
/// beside `guard.rs`'s parse, since a built predicate, as the graph's [`Guard`] holds it, keeps
/// no place in the document, and finding places is the reads' alone.
fn subjects(at: &Pointer, written: &Value) -> Vec<Pointer> {
    match written.get("op").and_then(Value::as_str) {
        Some("and" | "or") => {
            let conditions = written.get("conditions").and_then(Value::as_array);
            let at = at.key("conditions");
            (conditions.into_iter().flatten().enumerate())
                .flat_map(|(index, condition)| subjects(&at.index(index), condition))
                .collect()
        }
        Some("not") => {
            let condition = written.get("condition").unwrap_or(&Value::Null);
            subjects(&at.key("condition"), condition)
        }
        Some(_) | None => vec![at.key("subject")],
    }
}

/// Adds a finding at `at` of each read of `expression`, where it `stands`, that `reading` may
/// not make, and of each place where it takes a value whole; of two reads that say one thing,
/// the findings stand once.
fn expression(
    findings: &mut Findings,
    at: &Pointer,
    expression: &jsonata::Expression,
    reading: &Reading<'_>,
    stands: Stands,
) {
    whole::judge(findings, at, expression);
    let secret = match stands {
        Stands::Configuration => secret(expression),
        Stands::Elsewhere => None,
    };
    for read in expression.reads() {
        if let Some((rule, message)) = named(read.within().chain(read.steps()), reading, secret) {
            findings.add(at.clone(), rule, message);
        }
    }
}

/// Returns the name of the secret that `expression` reads, where the whole of it is the read
/// of one, `secrets.<name>`, and nothing more (document §4).
pub(crate) fn secret(expression: &jsonata::Expression) -> Option<&str> {
    let Gives::Read(read) = expression.gives() else {
        return None;
    };
    match (read.within().next(), read.steps()) {
        (None, [Step::Key(source), Step::Key(name)]) if source == "secrets" => Some(name),
        _ => None,
    }
}

/// Returns the rule and the sentence of the finding of the read whose keys and indexes, from the
/// whole of what it reads from, are `steps`, where `reading` may not make it; none where it may. `secret` is the name
/// of the secret that the read may read, where it is the whole of an expression in an effect's
/// configuration.
fn named<'s>(
    steps: impl Iterator<Item = &'s Step>,
    reading: &Reading<'_>,
    secret: Option<&str>,
) -> Option<(Rule, String)> {
    let steps: Vec<&Step> = steps
        .skip_while(|step| matches!(step, Step::Index(_)))
        .collect();
    let Some((Step::Key(source), after)) = steps.split_first() else {
        return None;
    };
    let source = source.as_str();
    let mut steps = after.iter().copied();
    let mut keys = after.iter().filter_map(|step| match step {
        Step::Key(key) => Some(key.as_str()),
        Step::Index(_) => None,
    });
    let reader = reading.reader;
    match (source, reader) {
        ("event", Reader::Mapping)
        | ("input", Reader::Node | Reader::Edge | Reader::Output)
        | ("now" | "space", Reader::Node | Reader::Edge) => None,
        ("run", Reader::Node | Reader::Edge) => keys.next().and_then(|key| {
            (!RUN_FIELDS.contains(&key))
                .then(|| (Rule::UnknownReference, one_of("The run", &RUN_FIELDS, key)))
        }),
        ("steps", Reader::Node | Reader::Edge | Reader::Output) => match steps.next() {
            Some(Step::Key(id)) => node(reading, id, steps.next()),
            next @ (Some(Step::Index(_)) | None) => whole::stops(Alone::Steps, next),
        },
        ("secrets", Reader::Node | Reader::Edge | Reader::Output) if secret.is_some() => {
            let name = keys.next()?;
            name.parse::<SecretName>().is_err().then(|| {
                let message = format!(
                    "A secret's name is written as a space's name is, in groups of lower-case \
                     letters and digits joined by single hyphens or underscores, {} characters \
                     at most, and {} is not.",
                    Space::LONGEST,
                    Value::from(name)
                );
                (Rule::NotAName, message)
            })
        }
        ("secrets", Reader::Node | Reader::Edge | Reader::Output) => Some((
            Rule::ReadNotAllowed,
            "A secret is read only as the whole of an expression in the configuration of an \
             effect or a process, and this read is not one."
                .to_owned(),
        )),
        ("event", Reader::Node | Reader::Edge | Reader::Output) => Some((
            Rule::ReadNotAllowed,
            "\"event\" is read only where a trigger reads its event, in its \"input_mapping\" or \
             its \"key\", and this read stands elsewhere."
                .to_owned(),
        )),
        (source, Reader::Mapping) if SOURCES.contains(&source) => Some((
            Rule::ReadNotAllowed,
            format!(
                "A trigger's \"input_mapping\" reads \"event\" alone, and this read names {}.",
                Value::from(source)
            ),
        )),
        ("now" | "run" | "space", Reader::Output) => Some((
            Rule::ReadNotAllowed,
            format!(
                "The output reads \"input\" and \"steps\" alone, and this read names {}.",
                Value::from(source)
            ),
        )),
        (other, Reader::Node | Reader::Edge | Reader::Mapping | Reader::Output) => Some((
            Rule::NoSource,
            format!(
                "A read starts at a source, one of {}, and this one starts at {}.",
                SOURCES.join(", "),
                Value::from(other)
            ),
        )),
    }
}

/// Returns the rule and the sentence of the finding of a read of the node `id` by `field`, the
/// step that follows it, where
/// `reading` does not give it: a node that the document does not hold, where its nodes were
/// read, which is `unknown_reference`, as an edge's end that names such a node is; a node that
/// the document holds and from which no path leads to the reader, where its edges were read
/// too, which is `not_an_ancestor`; no step, or an index, since a node is no source alone; a
/// field that a node is not read at; and `output`, where only the node's port `error` leads to
/// the reader. None where it gives it.
fn node(reading: &Reading<'_>, id: &str, field: Option<&Step>) -> Option<(Rule, String)> {
    let quoted = Value::from(id);
    let name = Name(id.to_owned());
    if reading.ids.is_some_and(|ids| !ids.contains(&name)) {
        let message = format!("The document holds no node {quoted}.");
        return Some((Rule::UnknownReference, message));
    }
    let known = (reading.nodes.as_ref()).is_none_or(|nodes| nodes.contains_key(&name));
    if !known {
        let message = format!(
            "A read names a node from which a path of edges leads to its reader, and no path \
             leads from {quoted} to this one."
        );
        return Some((Rule::NotAnAncestor, message));
    }
    let error_alone = (reading.nodes.as_ref()).is_some_and(|nodes| nodes.get(&name) == Some(&true));
    let Some(Step::Key(field)) = field else {
        return whole::stops(Alone::Node, field);
    };
    match field.as_str() {
        field if !NODE_FIELDS.contains(&field) => Some((
            Rule::UnknownReference,
            one_of("A node", &NODE_FIELDS, field),
        )),
        "output" if error_alone => Some((
            Rule::ReadNotAllowed,
            format!(
                "Only the port \"error\" of {quoted} leads to this reader, and nothing is emitted \
                 on \"error\": read the node's error, at steps.{}.error.",
                Step::Key(id.to_owned())
            ),
        )),
        _ => None,
    }
}

/// Returns the finding of a read of `what` at `key`, which is none of `keys`.
fn one_of(what: &str, keys: &[&str], key: &str) -> String {
    format!(
        "{what} is read at one of {}, and {} is none of them.",
        keys.join(", "),
        Value::from(key)
    )
}
