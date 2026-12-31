// SPDX-License-Identifier: Apache-2.0
//! A document of the old format, field by field (converting §3): its top, its nodes, its edges and its message edges, each in the order of the old file, and the fields of each in the order of the document page's tables.
//!
//! The old format held the document's name, its description and the fields that go at the top, and all else under `graph`; a field that stands at the other of the two places is one that no row names. What no row names stands where it stood, and is said to be left: a field of the top at the top, and one of `graph` in a `graph` that holds such fields alone. A part that is of no form that the old format had, a node that is no object or a list that is none, stands as it stood in its place, and is said to be left, as a value.

mod edges;
mod node;
mod own;
mod schema;
mod trigger;

use std::collections::BTreeMap;

use graphs::WorkflowName;
use output::LeftWhat;

use self::edges::{edge, message};
use self::node::node;
use self::schema::input_schema;
use crate::fields::{Fields, Made};
use crate::new::{New, Origin};
use crate::old::{Json, Old};
use crate::said::Said;
use crate::value::{Takes, value};

/// The key by which the old format stated its version.
pub(crate) const OLD_VERSION: &str = "agent_spec_version";

/// The version of the old format.
const VERSION: f64 = 4.0;

/// The fields of the old top that this format has none for, and that go (converting §4, `dropped`).
const DROPPED: [&str; 5] = [
    "display_name",
    "language",
    "priority",
    "terminations",
    "outcome_policies",
];

/// How many edges enter a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Joins {
    /// One, or none.
    OneOrNone,
    /// More than one.
    Several,
}

/// What stands around a node that converting it reads: the document's name, its edges, and the kinds that `--kind` names.
#[derive(Clone, Copy)]
pub(crate) struct Around<'o> {
    /// The document's `name`, where it is a text.
    pub(crate) name: Option<&'o str>,
    /// The document's edges, as the old file has them.
    pub(crate) edges: &'o [Old],
    /// Each type that `--kind` names, with its kind.
    pub(crate) kinds: &'o BTreeMap<String, String>,
}

impl Around<'_> {
    /// Returns how many edges enter the node `id`.
    fn joins(&self, id: Option<&str>) -> Joins {
        let enters = |edge: &&Old| id.is_some() && text(edge, "target") == id;
        match self.edges.iter().filter(enters).nth(1) {
            Some(_) => Joins::Several,
            None => Joins::OneOrNone,
        }
    }

    /// Returns whether an edge leaves the port `port` of the node `id`.
    fn leaves(&self, id: Option<&str>, port: &str) -> bool {
        let leaves = |edge: &Old| {
            id.is_some() && text(edge, "source") == id && text(edge, "source_port") == Some(port)
        };
        self.edges.iter().any(leaves)
    }
}

/// Returns the text that `old` holds as `key`, where it holds one.
fn text<'o>(old: &'o Old, key: &str) -> Option<&'o str> {
    old.member(key).and_then(Old::text)
}

/// Returns whether `old` is a document of the old format: an object whose `agent_spec_version` is `4`.
pub(crate) fn is_old(old: &Old) -> bool {
    match old.member(OLD_VERSION).map(|version| &version.json) {
        Some(Json::Number(text)) => text.parse() == Ok(VERSION),
        Some(Json::Null | Json::Bool(_) | Json::Text(_) | Json::List(_) | Json::Object(_))
        | None => false,
    }
}

/// Returns the document's name, where `old` states one that names a workflow (document §1).
pub(crate) fn name(old: &Old) -> Option<&str> {
    text(old, "name").filter(|name| WorkflowName::written(name).is_some())
}

/// Returns the document that `old`, a document of the old format, becomes, where `--kind` names `kinds`, each a type with its kind, and says what goes with it.
pub(crate) fn converted(old: &Old, kinds: &BTreeMap<String, String>, said: &mut Said) -> New {
    let mut top = Fields::of(old).unwrap_or_default();
    let mut made = Made::default();
    if let Some(version) = top.required(OLD_VERSION) {
        made.put("kinegraph", New::bare("1".to_owned(), Origin::of(version)));
    }
    if let Some(stated) = top.required("name") {
        if name(old).is_some() {
            made.stand("name", Some(stated));
        } else {
            made.leave("name", stated, LeftWhat::Value, said);
        }
    }
    made.stand("description", top.take("description"));
    let graph = top.required("graph");
    let mut inside = graph.and_then(Fields::of).unwrap_or_default();
    let _version_of_the_file = inside.take("schema_version");
    input_schema(inside.take("input_data_schema"), &mut made, said);
    let (nodes, edges) = (inside.required("nodes"), inside.take("edges"));
    let around = Around {
        name: text(old, "name"),
        edges: edges.and_then(Old::items).unwrap_or_default(),
        kinds,
    };
    each("nodes", nodes, &mut made, said, |old, said| {
        node(old, &around, said)
    });
    each("edges", edges, &mut made, said, edge);
    let messages = inside.take("message_edges");
    each("messages", messages, &mut made, said, message);
    if let Some(output) = inside.take("output") {
        made.put("output", value(output, Takes::Expression, said));
    }
    if let Some(graph) = graph {
        if graph.members().is_none() {
            made.leave("graph", graph, LeftWhat::Value, said);
        } else {
            let mut rest = Made::default();
            rest.leave_rest(inside, said);
            if !rest.is_empty() {
                made.put("graph", rest.object(Origin::of(graph)));
            }
        }
    }
    for field in DROPPED {
        top.dropped(field, said);
    }
    made.leave_rest(top, said);
    made.object(Origin::of(old))
}

/// Adds to `made` the list `name` of what `item` makes of each item of `old`, where the old file states it; or `old` as it stood, said to be left, where it is no list.
pub(crate) fn each(
    name: &str,
    old: Option<&Old>,
    made: &mut Made,
    said: &mut Said,
    mut item: impl FnMut(&Old, &mut Said) -> New,
) {
    let Some(old) = old else {
        return;
    };
    match old.items() {
        Some(items) => {
            let items = items.iter().map(|old| item(old, said)).collect();
            made.put(name, New::list(items, Origin::of(old)));
        }
        None => made.leave(name, old, LeftWhat::Value, said),
    }
}

/// Returns what `fill` makes of the fields of `old`, an object of a list, which adds those of the new object and leaves those that no row names; or `old` as it stood, said to be left, where it is no object.
pub(crate) fn object(
    old: &Old,
    said: &mut Said,
    fill: impl FnOnce(&mut Fields<'_>, &mut Made, &mut Said),
) -> New {
    let Some(mut fields) = Fields::of(old) else {
        said.left(old, LeftWhat::Value);
        return New::stood(old);
    };
    let mut made = Made::default();
    fill(&mut fields, &mut made, said);
    made.leave_rest(fields, said);
    made.object(Origin::of(old))
}
