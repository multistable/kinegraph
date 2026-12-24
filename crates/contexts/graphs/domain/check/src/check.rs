// SPDX-License-Identifier: Apache-2.0
//! The check of a document beside its project's lock file: its fields and their forms
//! (document §7, 1), its kinds, and its structure, into a graph or refused with findings.

use std::collections::BTreeMap;

use graphs::bounds::MOST_LABEL_CHARACTERS;
use graphs::{
    Finding, Join, KindAndVersion, KindName, KindVersion, Name, OnError, Rule, WorkflowName,
};
use number::{Whole, whole_number};
use pointer::Pointer;
use serde_json::{Map, Value};

use crate::digest::digest;
use crate::findings::{Findings, Object, Refused};
use crate::forms::{self, grouped, guard, optional, reads};
use crate::graph::{Edge, Graph, Guard, Node, Shape};
use crate::kinds::{Carried, Checked, Core, Judged, Ports, carried};
use crate::lock::{Key, LockFile, Manifest, Written};
use crate::manifested;
use crate::names;
use crate::parse::Parsed;
use crate::read::{self, Reading};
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

/// Returns the six joins, each by its word, in the order of foundations §2.2's table, as the
/// published language states them.
fn joins() -> [(&'static str, Join); 6] {
    Join::ALL.map(|join| (join.word(), join))
}

/// Returns what a node's failure does, each by its word, in the order of document §2's row, as
/// the published language states them (foundations §2.3).
fn on_errors() -> [(&'static str, OnError); 2] {
    OnError::ALL.map(|on_error| (on_error.word(), on_error))
}

/// The finding of a field that holds a list, where it holds another value.
pub(crate) const NOT_A_LIST: &str = "This field holds a list, and this value is not one.";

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
    /// What its failure does, where it was read: [`OnError::LEFT_OUT`] where it is left out.
    pub(crate) on_error: Option<OnError>,
    /// Its kind, where this build checks it, and its ports where its configuration gives them.
    pub(crate) checked: Option<(Checked, Option<Ports>)>,
    /// The manifest that it was checked by, where its kind is an effect.
    pub(crate) manifest: Option<Manifest>,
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
    /// Its guard, as judged: none where it writes none.
    pub(crate) when: Result<Option<Guard>, Refused>,
}

/// Returns the graph of the document that `parsed` holds, checked beside its project's
/// `lock_file`, or the findings that refuse it, in the order of the places that they point at,
/// and then by message as text (types §3). The graph holds the manifests of the kinds that its
/// nodes name.
///
/// This build checks a node of `on_start`, `transform`, `switch` or `wait` (kinds §2, §4, §7),
/// and of an effect by its kind's manifest in the lock file: what document §7 refuses of fields
/// and their forms, ids, edges, ports, triggers and an edge on the port `error`, that a node of
/// more than one in-edge names its join (foundations §2.2), and what kinds §9 refuses of the
/// four. It refuses a kind with a namespace whose manifest the lock file does not hold, and,
/// with a finding that says that it does not check them, any other kind, a wait's `until`, a
/// message edge, which enters a call, and what the effect's own check names.
/// Each value at a position that takes an expression is judged and given by its form, each
/// expression parsed within its bounds, and each guard as an expression or a predicate built
/// within its own (bounds §2), before the graph is made (bounds §6, B2). A schema is kept as
/// written, but for an effect's schema of `main`, in which each position that the node states is
/// the node's schema.
///
/// # Errors
///
/// Returns every finding of the document; a document with any gives no graph.
pub fn check(parsed: &Parsed, lock_file: &LockFile) -> Result<Graph, Vec<Finding>> {
    let mut findings = Findings::default();
    let graph = document(&mut findings, parsed.value(), lock_file);
    match graph {
        Some(graph) if findings.is_empty() => Ok(graph),
        Some(_) | None => Err(findings.located(parsed)),
    }
}

/// Returns the graph of `value`, checked beside `lock_file`, where every field that it needs
/// was read.
fn document(findings: &mut Findings, value: &Value, lock_file: &LockFile) -> Option<Graph> {
    let at = Pointer::root();
    let document = findings
        .object(&at, value, Object::Document, &DOCUMENT)
        .ok()?;
    let version = findings
        .required(&at, document, Object::Document, "kinegraph")
        .ok()
        .map(|version| version.as_number().and_then(whole_number));
    if version.is_some_and(|version| version != Some(Whole::Unsigned(1))) {
        let message = "This format is at version 1, and the document states another.";
        findings.add(
            at.key("kinegraph"),
            Rule::WrongFormatVersion,
            message.to_owned(),
        );
    }
    let name = findings
        .required(&at, document, Object::Document, "name")
        .ok();
    let name = name.and_then(|name| workflow_name(findings, &at.key("name"), name));
    if let Some(description) = document.get("description") {
        findings.text(&at.key("description"), description).ok();
    }
    let input_at = at.key("input_schema");
    let input_schema = document.get("input_schema").and_then(|schema| {
        let schema = findings.schema(&input_at, schema).ok()?;
        read::schema(findings, &input_at, &schema, Reading::Input).ok()
    });
    let nodes = findings
        .required(&at, document, Object::Document, "nodes")
        .ok();
    let nodes = nodes.and_then(|nodes| {
        let node = |findings: &mut Findings, at: &Pointer, value: &Value| {
            node(findings, at, value, lock_file)
        };
        list(findings, &at.key("nodes"), nodes, node)
    });
    if nodes.as_ref().is_some_and(Vec::is_empty) {
        let message = "A document holds at least one node, and this list holds none.";
        findings.add(at.key("nodes"), Rule::OutOfBounds, message.to_owned());
    }
    let edges = document.get("edges").map_or(Some(Vec::new()), |edges| {
        list(findings, &at.key("edges"), edges, edge)
    });
    if let Some(messages) = document.get("messages") {
        let at = at.key("messages");
        let found = match messages.as_array().map(Vec::is_empty) {
            Some(true) => None,
            Some(false) => Some((Rule::NotChecked, "This build does not check \"messages\".")),
            None => Some((Rule::WrongForm, NOT_A_LIST)),
        };
        if let Some((rule, message)) = found {
            findings.add(at, rule, message.to_owned());
        }
    }
    let output = optional(findings, &at, document, "output", forms::value);
    structure::judge(findings, nodes.as_deref(), edges.as_deref());
    let written = output.as_ref().ok().and_then(Option::as_ref);
    reads::judge(findings, value, nodes.as_deref(), edges.as_deref(), written);
    let nodes = nodes?;
    let manifests: BTreeMap<Key, Manifest> = nodes
        .iter()
        .filter_map(|read| read.manifest.clone())
        .map(|manifest| (Key::of(manifest.kind(), manifest.version()), manifest))
        .collect();
    let nodes = nodes
        .into_iter()
        .map(|read| read.node)
        .collect::<Option<_>>()?;
    let edges = edges?.into_iter().map(graph_edge).collect::<Option<_>>()?;
    let manifests = manifests.into_values().collect();
    Some(Graph::new(
        digest(value),
        name?,
        input_schema,
        output.ok()?,
        nodes,
        edges,
        manifests,
    ))
}

/// Returns each item of `value`, a list at `at`, read by `read`; none, with a finding, where
/// it is no list.
pub(crate) fn list<T>(
    findings: &mut Findings,
    at: &Pointer,
    value: &Value,
    read: impl Fn(&mut Findings, &Pointer, &Value) -> T,
) -> Option<Vec<T>> {
    let Some(items) = value.as_array() else {
        findings.add(at.clone(), Rule::WrongForm, NOT_A_LIST.to_owned());
        return None;
    };
    let items = items.iter().enumerate();
    Some(
        items
            .map(|(index, item)| read(findings, &at.index(index), item))
            .collect(),
    )
}

/// Returns a workflow's name, with a finding where `value` is none (document §1).
fn workflow_name(findings: &mut Findings, at: &Pointer, value: &Value) -> Option<WorkflowName> {
    let name = names::workflow_name(value);
    if name.is_none() {
        let message = "This is not a workflow's name, which is groups of lower-case letters and \
                       digits joined by single hyphens.";
        findings.add(at.clone(), Rule::NotAName, message.to_owned());
    }
    name
}

/// Judges what a node, `object` at `at`, says of itself for a reader: its label, text of
/// [`MOST_LABEL_CHARACTERS`] characters at most, out of its bounds where it is longer and of
/// another form where it is no text, and its description, text.
fn described(findings: &mut Findings, at: &Pointer, object: &Map<String, Value>) {
    if let Some(label) = object.get("label") {
        let rule = match label.as_str() {
            Some(text) if text.chars().count() <= MOST_LABEL_CHARACTERS => None,
            Some(_) => Some(Rule::OutOfBounds),
            None => Some(Rule::WrongForm),
        };
        if let Some(rule) = rule {
            let message = format!(
                "A label is text of {} characters at most, and this value is not.",
                grouped(MOST_LABEL_CHARACTERS)
            );
            findings.add(at.key("label"), rule, message);
        }
    }
    if let Some(description) = object.get("description") {
        findings.text(&at.key("description"), description).ok();
    }
}

/// Returns a node, read beside `lock_file`; its graph's node where every field that the node
/// needs was read.
fn node(findings: &mut Findings, at: &Pointer, value: &Value, lock_file: &LockFile) -> ReadNode {
    let mut read = ReadNode {
        at: at.clone(),
        id: None,
        states_join: false,
        on_error: None,
        checked: None,
        manifest: None,
        node: None,
    };
    let Ok(object) = findings.object(at, value, Object::Node, &NODE) else {
        return read;
    };
    let id = findings.required(at, object, Object::Node, "id").ok();
    read.id = id.and_then(|id| findings.name(&at.key("id"), id).ok());
    let kind = findings.required(at, object, Object::Node, "kind").ok();
    let kind = kind.and_then(|kind| kind_of(findings, &at.key("kind"), kind));
    described(findings, at, object);
    let when = optional(findings, at, object, "when", guard);
    read.states_join = object.contains_key("join");
    let join = findings.one_of(at, object, "join", &joins()).ok().flatten();
    let on_error = findings
        .one_of(at, object, "on_error", &on_errors())
        .ok()
        .flatten();
    read.on_error = if object.contains_key("on_error") {
        on_error
    } else {
        Some(OnError::LEFT_OUT)
    };
    let Some((kind, version, carried)) = kind else {
        return read;
    };
    let written = Value::from(KindAndVersion::of(&kind, &version).0);
    let (checked, Judged { ports, shape }) = match carried {
        Carried::Core(core) => (
            Checked::Core(core),
            of_core(findings, at, object, core, &written),
        ),
        Carried::Unchecked => {
            let message = format!("This build does not check {written}.");
            findings.add(at.key("kind"), Rule::NotChecked, message);
            return read;
        }
        Carried::Manifested => {
            let Some((manifest, ports, shape)) =
                of_effect(findings, at, object, lock_file, (&kind, &version), &written)
            else {
                return read;
            };
            read.manifest = Some(manifest);
            let ports = Some(ports);
            (Checked::Effect, Judged { ports, shape })
        }
    };
    read.node = read
        .id
        .clone()
        .zip(ports.clone())
        .zip(shape)
        .zip(when.ok())
        .map(|(((id, ports), shape), when)| Node {
            id,
            kind,
            version,
            shape,
            ports: ports.into_iter().map(|(port, _)| port).collect(),
            join: join.unwrap_or(Join::LEFT_OUT),
            when,
            on_error: on_error.unwrap_or(OnError::LEFT_OUT),
        });
    read.checked = Some((checked, ports));
    read
}

/// Judges a node, `object` at `at`, whose kind with a namespace is `kind`, written `written`,
/// by the kind's manifest in `lock_file`, and returns the manifest, the node's ports and its
/// shape, where every field that it holds was taken; none,
/// with a finding at the kind, where the lock file holds no manifest of the kind, or holds a
/// process's or a trigger's, which this build does not check (document §2).
fn of_effect(
    findings: &mut Findings,
    at: &Pointer,
    object: &Map<String, Value>,
    lock_file: &LockFile,
    (kind, version): (&KindName, &KindVersion),
    written: &Value,
) -> Option<(Manifest, Ports, Option<Shape>)> {
    let Some(manifest) = lock_file.manifest(kind, version) else {
        let message = format!(
            "The lock file holds no manifest of {written}, which the check needs of a kind with a \
             namespace: add the manifest that the kind's code gives to the lock file."
        );
        findings.add(at.key("kind"), Rule::NoManifest, message);
        return None;
    };
    match manifest.shape() {
        Written::Effect => {}
        Written::Process | Written::Trigger => {
            let message = format!("This build does not check {written}.");
            findings.add(at.key("kind"), Rule::NotChecked, message);
            return None;
        }
    }
    let (ports, shape) = manifested::judge(findings, at, object, manifest, written);
    Some((manifest.clone(), ports, shape))
}

/// Judges what a node of `core`, `object` at `at`, writes beside its configuration, and its
/// configuration, and returns its ports and its shape, as [`Core::configuration`] does.
/// `written` is its kind and version, as the node writes them.
fn of_core(
    findings: &mut Findings,
    at: &Pointer,
    object: &Map<String, Value>,
    core: Core,
    written: &Value,
) -> Judged {
    for field in ["retry", "timeout_seconds"]
        .into_iter()
        .filter(|field| object.contains_key(*field))
    {
        let quoted = Value::from(field);
        let message = format!(
            "A node of {written} takes no {quoted}, since its kind's work is not done in attempts."
        );
        findings.add(at.key(field), Rule::FieldNotTaken, message);
    }
    if object.contains_key("connection") {
        let message =
            format!("A node of {written} takes no \"connection\", since its kind acts under none.");
        findings.add(at.key("connection"), Rule::FieldNotTaken, message);
    }
    let empty = Value::Object(Map::new());
    match object.get("with") {
        Some(with) => core.configuration(findings, &at.key("with"), with),
        None => core.configuration(findings, at, &empty),
    }
}

/// Returns the kind's name and version that `value` writes, `name@version`, and what the
/// kind is to this build; none, with a finding, where it is not written so, or kinegraph
/// carries no such kind (document §2).
fn kind_of(
    findings: &mut Findings,
    at: &Pointer,
    value: &Value,
) -> Option<(KindName, KindVersion, Carried)> {
    let Some((kind, version)) = names::kind_and_version(value) else {
        let message = "This is not a kind and its version, written `name@version` in letters, \
                       digits, `_`, `.` and `-`.";
        findings.add(at.clone(), Rule::NotAName, message.to_owned());
        return None;
    };
    let Some(carried) = carried(&kind, &version) else {
        let quoted = Value::from(KindAndVersion::of(&kind, &version).0);
        let message = format!(
            "kinegraph carries no kind {quoted}, and a kind with no namespace is one of its own, \
             at version 1."
        );
        findings.add(at.clone(), Rule::UnknownReference, message);
        return None;
    };
    Some((kind, version, carried))
}

/// Returns an edge, read.
fn edge(findings: &mut Findings, at: &Pointer, value: &Value) -> ReadEdge {
    let mut read = ReadEdge {
        at: at.clone(),
        from: None,
        port: None,
        to: None,
        when: Ok(None),
    };
    let Ok(object) = findings.object(at, value, Object::Edge, &EDGE) else {
        return read;
    };
    let from = findings.required(at, object, Object::Edge, "from").ok();
    read.from = from.and_then(|from| findings.name(&at.key("from"), from).ok());
    read.port = match object.get("port") {
        Some(port) => findings
            .name(&at.key("port"), port)
            .ok()
            .map(|port| (port, at.key("port"))),
        None => Some((Name::main(), at.clone())),
    };
    let to = findings.required(at, object, Object::Edge, "to").ok();
    read.to = to.and_then(|to| findings.name(&at.key("to"), to).ok());
    read.when = optional(findings, at, object, "when", guard);
    read
}

/// Returns the graph's edge of an edge that was read whole.
fn graph_edge(read: ReadEdge) -> Option<Edge> {
    Some(Edge {
        from: read.from?,
        port: read.port?.0,
        to: read.to?,
        when: read.when.ok()?,
    })
}
