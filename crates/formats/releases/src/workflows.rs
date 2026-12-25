// SPDX-License-Identifier: Apache-2.0
//! `workflows`: the list of a space's workflows, by their names, each with the digest of its live revision where it has one (API §5, §7.2).
//!
//! It is a list as API §5 states one: it takes `limit` and `after`, and answers `items`, with `next` where more remain. The bounds of `limit`, 1 to 100, and what it is where it is left out, 50, are stated once, beside the body, and its schema and what answers the call read them there.

use graphs::{Digest, WorkflowName};
use schemars::JsonSchema;
use serde::Serialize;

/// The body of `workflows`: a list's members (API §5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct WorkflowsBody {
    /// How many workflows to answer with, from 1 to 100. Left out, 50.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = WorkflowsBody::LEAST_LIMIT, max = WorkflowsBody::MOST_LIMIT))]
    pub limit: Option<u8>,
    /// The `next` of an earlier reply, sent back exactly as it came and with the same other members, for the workflows that follow. Left out, the list starts at its first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

impl WorkflowsBody {
    /// The fewest workflows that a page may hold: a list's `limit` is "from 1 to 100" (API §5).
    pub const LEAST_LIMIT: u8 = 1;

    /// The most workflows that a page may hold: a list's `limit` is "from 1 to 100" (API §5).
    pub const MOST_LIMIT: u8 = 100;

    /// How many workflows a page holds where `limit` is left out: it "is 50 where left out" (API §5).
    pub const LIMIT_LEFT_OUT: u8 = 50;
}

/// What `workflows` answers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct WorkflowsReply {
    /// The space's workflows, in the order of their names.
    pub items: Vec<Workflow>,
    /// A text that the server made, which a client sends back as `after` for the workflows that follow. Left out where none remain.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}

/// A workflow of a space, by its name: what a document states, kept under a name in a space, with at most one of its revisions live at a time (releases).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Workflow {
    /// The workflow's name.
    pub name: WorkflowName,
    /// The digest of its live revision. Left out where it has none: it is retired.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<Digest>,
}
