// SPDX-License-Identifier: Apache-2.0
//! `deploy`: what a deployment is given, and what a deployment that is made answers (deployments §2, §5 to §7; API §7.2).
//!
//! A body states each workflow in one of two ways, by a document or by a workflow's name with the digest of a revision that the workflow already has, and gives the manifests of the kinds that its documents name. A deployment that is made answers with its number and the changes that it made. A change is a workflow added, with its first live revision; retired, with none; or changed, with the revision that is live after it and what differs between the two.

use std::num::NonZeroU32;

use graphs::{Digest, KindAndVersion, Name, WorkflowName};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::Labels;

/// The body of `deploy`: what a deployment is given, as API §7.2's table states it: `workflows`, `manifests`, `prune`, `labels` and `evidence`.
///
/// It is read as a server reads it, after its schema has passed it: of what the schema passes, the reader refuses only a label's text past a value's bound (bounds §1), which a schema cannot state, since it counts characters, and it judges nothing that a stage of the deployment judges.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Deploy {
    /// The workflows that the deployment states, each in one of two ways. Two of one name are the deployment's to refuse (deployments §8, `name_twice`), so the schema does not.
    pub workflows: Vec<StatedWorkflow>,
    /// The manifests of the kinds that its documents name, one for each kind and version that is not kinegraph's own, each as a JSON object. The check reads each at the deployment's first stage, and refuses one that is not a manifest (deployments §8, `manifest_refused`), so a manifest that it would refuse reaches it. Left out, the deployment gives none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manifests: Option<Vec<Map<String, Value>>>,
    /// True where the deployment prunes: it retires every workflow that is live in the space and that it does not state (deployments §2). Left out, or false, it prunes none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prune: Option<bool>,
    /// The deployment's labels, in the form of a run's (deployments §2): a name, written as a space's name is, with a text that holds no U+0000 and is within a value's bound. Left out, it has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub labels: Option<Labels>,
    /// The deployment's evidence: one JSON object that whoever deploys attaches for a reader, held to a value's bound (deployments §2). releases reads none of it. Left out, none is given; an empty object is evidence that was given.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence: Option<Map<String, Value>>,
}

/// A workflow that a deployment states: by a document, or by a workflow's name with the digest of a revision that the workflow already has (deployments §2). An item that is neither is refused.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
#[schemars(deny_unknown_fields)]
pub enum StatedWorkflow {
    /// By a document, whose `name` names its workflow (deployments §1).
    Document {
        /// The document, as a JSON object. The check reads it at the deployment's second stage, and each of its findings is a reason of the refusal (deployments §3, §8 `document_refused`), so a document that the check would refuse reaches it.
        document: Map<String, Value>,
    },
    /// By a workflow's name with the digest of a revision that the workflow already has, whichever it is, the live one among them (deployments §2).
    Revision {
        /// The workflow's name.
        name: WorkflowName,
        /// The revision's digest, as a text. The deployment's first stage reads it, and a digest that is not written as deployments §1 says is the reason `digest_unknown` there (deployments §8, item 2), so it is not refused before that stage.
        revision: String,
    },
}

/// What a deployment that is made answers (API §7.2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct DeployReply {
    /// The deployment's number in its space: the deployments of a space are numbered in the order in which they were made, from 1 and with no gap (deployments §7).
    pub number: NonZeroU32,
    /// The changes that it made, in the order of their workflows' names (deployments §7). A deployment that states what is live already makes none (deployments §5).
    pub changes: Vec<Change>,
}

/// One difference that a deployment makes: a workflow added or changed, with the revision that is live after it, or retired, with none (deployments §6, §7; API §7.2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "change", rename_all = "snake_case")]
pub enum Change {
    /// A workflow that had no live revision, and has one.
    Added {
        /// The workflow's name.
        workflow: WorkflowName,
        /// The digest of the revision that is live after the change.
        revision: Digest,
    },
    /// A workflow that had a live revision, and has none: a deployment that prunes retires each live workflow that it does not state (deployments §5).
    Retired {
        /// The workflow's name.
        workflow: WorkflowName,
    },
    /// A workflow whose live revision is another.
    Changed {
        /// The workflow's name.
        workflow: WorkflowName,
        /// The digest of the revision that is live after the change.
        revision: Digest,
        /// What differs between the revision that was live and the one that is.
        differs: Differs,
    },
}

/// What differs between two revisions of a workflow, in three lists (deployments §6). Two values differ where their canonical forms do, so every difference between two revisions is in at least one of the lists.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Differs {
    /// Each node, by its id, that only one of the two documents has, and each that both have and whose objects differ.
    pub nodes: Vec<Name>,
    /// Each other field of the document that differs, by its name: one of the fields of document §1 other than `nodes`, such as `edges` or `output` (deployments §6). It is a text until graphs' formats give a field's name a type, and then takes it.
    pub fields: Vec<String>,
    /// Each kind, with its version, that only one of the two names, and each whose manifest differs.
    pub kinds: Vec<KindAndVersion>,
}
