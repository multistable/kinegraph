// SPDX-License-Identifier: Apache-2.0
//! The forms of the names that a document and a manifest write of a kind: its name, its
//! namespace and its version (document §2), and an error type (errors §2); a workflow's name
//! and a kind and its version read from a value by their forms; and a document's workflow's name
//! and the kind of each of its nodes, read so, judging nothing.

use std::collections::BTreeSet;

use graphs::{KindAndVersion, KindName, KindVersion, WorkflowName};
use serde_json::Value;

use crate::parse::Parsed;

/// A document's workflow's name and the kind of each of its nodes, each with its version, read by
/// their forms alone and judging nothing else (document §1, §2). The kinds that a configuration
/// lists, in a field that its kind's manifest marks `node_kinds`, are not among them: they are
/// read with the kind that has such a field, which this build refuses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    /// The workflow's name, where the document writes one that is read.
    name: Option<WorkflowName>,
    /// The kind of each of its nodes, with its version, where it is read, once, in the order
    /// first written, kinegraph's own among them.
    kinds: Vec<KindAndVersion>,
}

impl Named {
    /// Returns the workflow's name, where the document writes one that is read.
    #[must_use]
    pub fn name(&self) -> Option<&WorkflowName> {
        self.name.as_ref()
    }

    /// Returns the kind of each of the document's nodes, with its version, where it is read,
    /// once, in the order first written, kinegraph's own among them. The kinds that a
    /// configuration lists in a field that its kind's manifest marks `node_kinds` are not here.
    #[must_use]
    pub fn kinds(&self) -> &[KindAndVersion] {
        &self.kinds
    }
}

/// Returns the workflow's name of the document that `parsed` holds, and the kind of each of its
/// nodes, with its version, read by their forms as the check reads them; not the kinds that a
/// configuration lists in a field that its kind's manifest marks `node_kinds`. It judges
/// nothing: what is not written so is left out, and a document that names these may yet be
/// refused.
#[must_use]
pub fn named(parsed: &Parsed) -> Named {
    let document = parsed.value().as_object();
    let name = document
        .and_then(|document| document.get("name"))
        .and_then(workflow_name);
    let nodes = document
        .and_then(|document| document.get("nodes"))
        .and_then(Value::as_array);
    let mut read = BTreeSet::new();
    let kinds = nodes
        .into_iter()
        .flatten()
        .filter_map(|node| node.get("kind"))
        .filter_map(kind_and_version)
        .map(|(kind, version)| KindAndVersion::of(&kind, &version))
        .filter(|written| read.insert(written.0.clone()))
        .collect();
    Named { name, kinds }
}

/// Returns the workflow's name that `value` writes, where it is one: groups of lower-case
/// letters and digits, joined by single hyphens (document §1).
pub(crate) fn workflow_name(value: &Value) -> Option<WorkflowName> {
    let group = |group: &str| {
        !group.is_empty()
            && group
                .chars()
                .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit())
    };
    let name = value.as_str().filter(|name| name.split('-').all(group));
    name.map(|name| WorkflowName(name.to_owned()))
}

/// Returns the kind's name and version that `value` writes, `name@version`, where it is
/// written so (document §2).
pub(crate) fn kind_and_version(value: &Value) -> Option<(KindName, KindVersion)> {
    let written = value.as_str().and_then(|text| text.split_once('@'));
    let (kind, version) =
        written.filter(|(kind, version)| kind_name(kind) && kind_version(version))?;
    Some((KindName(kind.to_owned()), KindVersion(version.to_owned())))
}

/// Returns whether `text` is 1 to `most` of letters, digits, `_`, `.` and `-`.
fn written(text: &str, most: usize) -> bool {
    (1..=most).contains(&text.len())
        && text
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "_.-".contains(character))
}

/// Returns whether `text` is a namespace, or a part of an error type: a lower-case letter and
/// then lower-case letters, digits and `_`.
pub(crate) fn namespace(text: &str) -> bool {
    let mut characters = text.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_lowercase())
        && characters.all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_'
        })
}

/// Returns whether `name` is written as a kind's name is: a namespace, a dot, and then 1 to 128
/// of letters, digits, `_`, `.` and `-`; or, with no namespace, 1 to 128 of letters, digits,
/// `_` and `-`.
pub(crate) fn kind_name(name: &str) -> bool {
    match name.split_once('.') {
        Some((space, rest)) => namespace(space) && written(rest, 128),
        None => written(name, 128),
    }
}

/// Returns whether `version` is written as a kind's version is: 1 to 64 of letters, digits,
/// `_`, `.` and `-`.
pub(crate) fn kind_version(version: &str) -> bool {
    written(version, 64)
}

/// Returns whether `text` is written as an error type is: two or more parts joined by dots,
/// each a namespace's form (errors §2).
pub(crate) fn error_type(text: &str) -> bool {
    text.contains('.') && text.split('.').all(namespace)
}
