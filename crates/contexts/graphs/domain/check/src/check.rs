// SPDX-License-Identifier: Apache-2.0
//! The check of a document: its fields and their forms (document §7, 1), its kinds, and its
//! structure, into a graph or refused with findings.

use graphs::{Join, KindName, KindVersion, Name, OnError, WorkflowName};
use pointer::Pointer;
use serde_json::{Map, Value};

use crate::finding::Finding;
use crate::findings::{Findings, Object};
use crate::graph::{Edge, Graph, Node};
use crate::kinds::{Carried, Core, Ports, carried};
use crate::parse::Parsed;
use crate::structure;

/// The fields that a document takes (document §1).
const DOCUMENT: [&str; 8] = [
    "kinegraph",
    "name",
    "description",
    "input_schema",
    "nodes",
    "edges",
    "messages",
    "output",
];

/// The fields that a node takes, beside what its kind takes under `with` (document §2).
const NODE: [&str; 11] = [
    "id",
    "kind",
    "label",
    "description",
    "join",
    "when",
    "on_error",
    "retry",
    "timeout_seconds",
    "connection",
    "with",
];

/// The fields that an edge takes (document §3).
const EDGE: [&str; 4] = ["from", "port", "to", "when"];

/// The six joins, by name (foundations §2.2).
const JOINS: [(&str, Join); 6] = [
    ("all_success", Join::AllSuccess),
    ("none_failed_min_one_success", Join::NoneFailedMinOneSuccess),
    ("all_done", Join::AllDone),
    ("any_success", Join::AnySuccess),
    ("any_failed", Join::AnyFailed),
    ("all_failed", Join::AllFailed),
];

/// What a node's failure does, by name (foundations §2.3).
const ON_ERROR: [(&str, OnError); 2] = [
    ("fail_run", OnError::FailRun),
    ("continue", OnError::Continue),
];

/// The finding of a field that holds a list, where it holds another value.
const NOT_A_LIST: &str = "This field holds a list, and this value is not one.";

/// The most characters of a node's label (document §2).
const LONGEST_LABEL: usize = 120;

/// A node, read: what the judgments of structure need of it, and the graph's node where every
/// field that it needs was read.
#[derive(Debug)]
pub(crate) struct ReadNode {
    /// Where the node stands.
    pub(crate) at: Pointer,
    /// Its id, where it is a name.
    pub(crate) id: Option<Name>,
    /// Whether it states a join, of whatever form.
    pub(crate) states_join: bool,
    /// Its kind, where this build checks it, and its ports where its configuration gives them.
    pub(crate) core: Option<(Core, Option<Ports>)>,
    /// The node, where every field that it needs was read.
    pub(crate) node: Option<Node>,
}

/// An edge, read: what the judgments of structure need of it.
#[derive(Debug)]
pub(crate) struct ReadEdge {
    /// Where the edge stands.
    pub(crate) at: Pointer,
    /// The id of the node that it leaves, where it is a name.
    pub(crate) from: Option<Name>,
    /// The port that it leaves, `main` where left out, and where a finding of the port points;
    /// none where the port is no name.
    pub(crate) port: Option<(Name, Pointer)>,
    /// The id of the node that it enters, where it is a name.
    pub(crate) to: Option<Name>,
    /// Its guard, as written.
    pub(crate) when: Option<Value>,
}

/// Returns the graph of the document that `parsed` holds, or the findings that refuse it,
/// in the order of the places that they point at, and then by message as text (types §3).
///
/// This build checks a node of `on_start`, `transform`, `switch` or `wait` (kinds §2, §4, §7):
/// what document §7 refuses of fields and their forms, ids, edges, ports and triggers, that a
/// node of more than one in-edge names its join (foundations §2.2), and what kinds §9 refuses
/// of the four. It refuses any other kind, a wait's `until`, and a message edge, which enters a
/// call, with a finding that says that it does not check them. An expression, a guard and a
/// schema are kept as written.
///
/// # Errors
///
/// Returns every finding of the document; a document with any gives no graph.
pub fn check(parsed: &Parsed) -> Result<Graph, Vec<Finding>> {
    let mut findings = Findings::default();
    let graph = document(&mut findings, parsed.value());
    match graph {
        Some(graph) if findings.is_empty() => Ok(graph),
        Some(_) | None => Err(findings.located(parsed)),
    }
}

/// Returns the graph of `value`, where every field that it needs was read.
fn document(findings: &mut Findings, value: &Value) -> Option<Graph> {
    let at = Pointer::root();
    let document = findings.object(&at, value, Object::Document, &DOCUMENT)?;
    let version = findings.required(&at, document, Object::Document, "kinegraph");
    if version.is_some_and(|version| version.as_f64() != Some(1.0)) {
        let message = "This format is at version 1, and the document states another.";
        findings.add(at.key("kinegraph"), message.to_owned());
    }
    let name = findings.required(&at, document, Object::Document, "name");
    let name = name.and_then(|name| workflow_name(findings, &at.key("name"), name));
    if let Some(description) = document.get("description") {
        findings.text(&at.key("description"), description);
    }
    let input_schema = document
        .get("input_schema")
        .and_then(|schema| findings.schema(&at.key("input_schema"), schema));
    let nodes = findings.required(&at, document, Object::Document, "nodes");
    let nodes = nodes.and_then(|nodes| list(findings, &at.key("nodes"), nodes, node));
    if nodes.as_ref().is_some_and(Vec::is_empty) {
        let message = "A document holds at least one node, and this list holds none.";
        findings.add(at.key("nodes"), message.to_owned());
    }
    let edges = document.get("edges").map_or(Some(Vec::new()), |edges| {
        list(findings, &at.key("edges"), edges, edge)
    });
    if let Some(messages) = document.get("messages") {
        let at = at.key("messages");
        match messages.as_array().map(Vec::is_empty) {
            Some(true) => {}
            Some(false) => findings.add(at, "This build does not check \"messages\".".to_owned()),
            None => findings.add(at, NOT_A_LIST.to_owned()),
        }
    }
    structure::judge(findings, nodes.as_deref(), edges.as_deref());
    let nodes = nodes?
        .into_iter()
        .map(|read| read.node)
        .collect::<Option<_>>()?;
    let edges = edges?.into_iter().map(graph_edge).collect::<Option<_>>()?;
    let output = document.get("output").cloned();
    Some(Graph::new(name?, input_schema, output, nodes, edges))
}

/// Returns each item of `value`, a list at `at`, read by `read`; none, with a finding, where
/// it is no list.
fn list<T>(
    findings: &mut Findings,
    at: &Pointer,
    value: &Value,
    read: impl Fn(&mut Findings, &Pointer, &Value) -> T,
) -> Option<Vec<T>> {
    let Some(items) = value.as_array() else {
        findings.add(at.clone(), NOT_A_LIST.to_owned());
        return None;
    };
    let items = items.iter().enumerate();
    Some(
        items
            .map(|(index, item)| read(findings, &at.index(index), item))
            .collect(),
    )
}

/// Returns a workflow's name, with a finding where `value` is none: groups of lower-case
/// letters and digits, joined by single hyphens (document §1).
fn workflow_name(findings: &mut Findings, at: &Pointer, value: &Value) -> Option<WorkflowName> {
    let group = |group: &str| {
        !group.is_empty()
            && group
                .chars()
                .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit())
    };
    let name = value.as_str().filter(|name| name.split('-').all(group));
    if name.is_none() {
        let message = "This is not a workflow's name, which is groups of lower-case letters and \
                       digits joined by single hyphens.";
        findings.add(at.clone(), message.to_owned());
    }
    name.map(|name| WorkflowName(name.to_owned()))
}

/// Returns a node, read; its graph's node where every field that the node needs was read.
fn node(findings: &mut Findings, at: &Pointer, value: &Value) -> ReadNode {
    let mut read = ReadNode {
        at: at.clone(),
        id: None,
        states_join: false,
        core: None,
        node: None,
    };
    let Some(object) = findings.object(at, value, Object::Node, &NODE) else {
        return read;
    };
    let id = findings.required(at, object, Object::Node, "id");
    read.id = id.and_then(|id| findings.name(&at.key("id"), id));
    let kind = findings.required(at, object, Object::Node, "kind");
    let kind = kind.and_then(|kind| kind_of(findings, &at.key("kind"), kind));
    if let Some(label) = object.get("label") {
        let label = label
            .as_str()
            .filter(|label| label.chars().count() <= LONGEST_LABEL);
        if label.is_none() {
            let message = "A label is text of 120 characters at most, and this value is not.";
            findings.add(at.key("label"), message.to_owned());
        }
    }
    if let Some(description) = object.get("description") {
        findings.text(&at.key("description"), description);
    }
    read.states_join = object.contains_key("join");
    let join = findings.one_of(at, object, "join", &JOINS);
    let on_error = findings.one_of(at, object, "on_error", &ON_ERROR);
    let Some((kind, version, carried)) = kind else {
        return read;
    };
    let written = Value::from(format!("{}@{}", kind.0, version.0));
    let core = match carried {
        Carried::Core(core) => core,
        Carried::Unchecked => {
            let message = format!("This build does not check {written}.");
            findings.add(at.key("kind"), message);
            return read;
        }
    };
    for field in ["retry", "timeout_seconds"]
        .into_iter()
        .filter(|field| object.contains_key(*field))
    {
        let quoted = Value::from(field);
        let message = format!(
            "A node of {written} takes no {quoted}, since its kind's work is not done in attempts."
        );
        findings.add(at.key(field), message);
    }
    if object.contains_key("connection") {
        let message =
            format!("A node of {written} takes no \"connection\", since its kind acts under none.");
        findings.add(at.key("connection"), message);
    }
    let empty = Value::Object(Map::new());
    let ports = match object.get("with") {
        Some(with) => core.configuration(findings, &at.key("with"), with),
        None => core.configuration(findings, at, &empty),
    };
    read.node = read.id.clone().zip(ports.clone()).map(|(id, ports)| Node {
        id,
        kind,
        version,
        shape: core.shape(),
        ports: ports.into_iter().map(|(port, _)| port).collect(),
        join: join.unwrap_or(Join::AllSuccess),
        when: object.get("when").cloned(),
        on_error: on_error.unwrap_or(OnError::FailRun),
        with: object.get("with").and_then(Value::as_object).cloned(),
    });
    read.core = Some((core, ports));
    read
}

/// Returns the kind's name and version that `value` writes, `name@version`, and what the
/// kind is to this build; none, with a finding, where it is not written so, or kinegraph
/// carries no such kind (document §2).
fn kind_of(
    findings: &mut Findings,
    at: &Pointer,
    value: &Value,
) -> Option<(KindName, KindVersion, Carried)> {
    let some = |text: &str, most: usize| {
        (1..=most).contains(&text.len())
            && text
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || "_.-".contains(character))
    };
    let namespace = |text: &str| {
        let mut characters = text.chars();
        characters
            .next()
            .is_some_and(|first| first.is_ascii_lowercase())
            && characters.all(|character| {
                character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_'
            })
    };
    let name = |name: &str| match name.split_once('.') {
        Some((space, rest)) => namespace(space) && some(rest, 128),
        None => some(name, 128),
    };
    let written = value.as_str().and_then(|text| text.split_once('@'));
    let Some((kind, version)) = written.filter(|(kind, version)| name(kind) && some(version, 64))
    else {
        let message = "This is not a kind and its version, written `name@version` in letters, \
                       digits, `_`, `.` and `-`.";
        findings.add(at.clone(), message.to_owned());
        return None;
    };
    let Some(carried) = carried(kind, version) else {
        let quoted = Value::from(format!("{kind}@{version}"));
        let message = format!(
            "kinegraph carries no kind {quoted}, and a kind with no namespace is one of its own, \
             at version 1."
        );
        findings.add(at.clone(), message);
        return None;
    };
    Some((
        KindName(kind.to_owned()),
        KindVersion(version.to_owned()),
        carried,
    ))
}

/// Returns an edge, read.
fn edge(findings: &mut Findings, at: &Pointer, value: &Value) -> ReadEdge {
    let mut read = ReadEdge {
        at: at.clone(),
        from: None,
        port: None,
        to: None,
        when: None,
    };
    let Some(object) = findings.object(at, value, Object::Edge, &EDGE) else {
        return read;
    };
    let from = findings.required(at, object, Object::Edge, "from");
    read.from = from.and_then(|from| findings.name(&at.key("from"), from));
    read.port = match object.get("port") {
        Some(port) => findings
            .name(&at.key("port"), port)
            .map(|port| (port, at.key("port"))),
        None => Some((Name("main".to_owned()), at.clone())),
    };
    let to = findings.required(at, object, Object::Edge, "to");
    read.to = to.and_then(|to| findings.name(&at.key("to"), to));
    read.when = object.get("when").cloned();
    read
}

/// Returns the graph's edge of an edge that was read whole.
fn graph_edge(read: ReadEdge) -> Option<Edge> {
    Some(Edge {
        from: read.from?,
        port: read.port?.0,
        to: read.to?,
        when: read.when,
    })
}
