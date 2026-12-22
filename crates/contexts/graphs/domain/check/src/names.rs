// SPDX-License-Identifier: Apache-2.0
//! A workflow's name, read from a value by its form (document §1), and a kind and its version,
//! read from one by the form that the published language judges (document §2); and a document's
//! workflow's name and the kind of each of its nodes, read so, judging nothing.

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
/// written so (document §2), as the published language judges the form.
pub(crate) fn kind_and_version(value: &Value) -> Option<(KindName, KindVersion)> {
    let written = KindAndVersion::written(value.as_str()?)?;
    Some((written.kind(), written.version()))
}
