// SPDX-License-Identifier: Apache-2.0
//! A node of the converted document that a scenario is converted beside: its id, what the check says that it takes for a stand-in, and the namespace of its kind, with the one rule that reads it, on the type of an error (converting §6).
//!
//! The old format's error types named no owner, and a kind states its own with its namespace here. So a type of one word is written with the namespace of the node's kind before it, in the three places of an old scenario that converting §6 names: [`Node::owned`] is the rule, and each of these places asks it. The namespace is that of the kind in the converted document, and of no type of the old format, since `--kind` may have named the kind.

use cli_graphs::NodeWork;
use graphs::{KindAndVersion, is_namespace};

use crate::new::{New, Origin};
use crate::old::Old;

/// A node of the document that a scenario is converted beside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Node {
    /// Its id.
    pub(super) id: String,
    /// What a scenario says of it.
    pub(super) work: NodeWork,
    /// The namespace of its kind, where that has one.
    namespace: Option<String>,
}

/// Returns `checked`, the nodes of a document as the check gives them, in their order, each with the namespace of the kind that `document`, the same document as its file writes it, names for it.
pub(crate) fn nodes(checked: Vec<(String, NodeWork)>, document: Option<&Old>) -> Vec<Node> {
    let written = document.and_then(|document| document.member("nodes")?.items());
    let written = written.unwrap_or_default();
    let namespace = |id: &str| {
        let named = |node: &&Old| node.member("id").and_then(Old::text) == Some(id);
        let kind = written.iter().find(named)?.member("kind")?.text()?;
        let kind = KindAndVersion::written(kind)?.kind();
        kind.namespace().map(str::to_owned)
    };
    let nodes = checked.into_iter().map(|(id, work)| Node {
        namespace: namespace(&id),
        id,
        work,
    });
    nodes.collect()
}

impl Node {
    /// Returns the port that stands for a failure of the node's work (foundations §2.3): `error` of an effect, `failed` of a process and of a call, and none of a node that takes no stand-in.
    pub(super) fn failing_port(&self) -> Option<&'static str> {
        match self.work {
            NodeWork::Effect => Some("error"),
            NodeWork::Process | NodeWork::Call => Some("failed"),
            NodeWork::Trigger { maps: _ } | NodeWork::Own => None,
        }
    }

    /// Returns `old`, the type of an error of the node, with the namespace of the node's kind before it, where the kind has one and `old` is one word, a text in the form of one part of an error type (errors §2); and none where it stands as it is.
    pub(super) fn owned(&self, old: &Old) -> Option<New> {
        let namespace = self.namespace.as_deref()?;
        let word = old.text().filter(|text| is_namespace(text))?;
        Some(New::text(&format!("{namespace}.{word}"), Origin::of(old)))
    }

    /// Returns `old` as it stands but for its member `key`, where it is an object that has it: the type of an error of the node, written as [`Self::owned`] says.
    pub(super) fn owned_at(&self, key: &str, old: &Old) -> New {
        let Some(members) = old.members() else {
            return New::stood(old);
        };
        let members = members.iter().map(|(name, member)| {
            let owned = (name == key).then(|| self.owned(member)).flatten();
            (name.clone(), owned.unwrap_or_else(|| New::stood(member)))
        });
        New::object(members.collect(), Origin::of(old))
    }
}
