// SPDX-License-Identifier: Apache-2.0
//! `revision`: one revision of a workflow, named by its digest, read whole: its document and the manifests that it holds (deployments §1, API §7.2).

use graphs::{Digest, WorkflowName};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Map, Value};

/// The body of `revision`: which revision to read, by its workflow and its digest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct RevisionBody {
    /// The workflow's name.
    pub workflow: WorkflowName,
    /// The revision's digest.
    pub revision: Digest,
}

/// What `revision` answers: the revision as it is kept, a document together with the manifests of the kinds that it names (deployments §1). A revision is never changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct RevisionReply {
    /// The revision's document, as a JSON object.
    pub document: Map<String, Value>,
    /// The manifests that the revision holds, one for each kind and version that its document names and that is not kinegraph's own, each as a JSON object. Empty where it names none.
    pub manifests: Vec<Map<String, Value>>,
}
