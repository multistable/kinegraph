// SPDX-License-Identifier: Apache-2.0
//! A deployment that is not made, with why: the stage that refused it and each reason of that stage (deployments §3, §8; API §7.2).
//!
//! A refusal is written with `stage` and `reasons`, by the names that the deployments page gives both. Each reason holds `reason`, its name, and `workflows`, the names of those that it is about, which is empty where it is about none; `kind`, where it is about a manifest; and `finding`, where the check made it (API §7.2). The stages and the reasons are the closed sets that deployments §8 states, the third stage's among them, which this build writes none of. A deployment that is refused is the problem `deployment_refused`, whose `details` are its refusal. Their names in a schema carry the context's word, `Deployment`, since they stand beside the server's own reasons there.

use graphs::{Finding, KindAndVersion, WorkflowName};
use schemars::JsonSchema;
use serde::Serialize;

/// A deployment that is not made: the stage that refused it, and every reason that the stage found (deployments §3, §8).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(rename = "DeploymentRefusal")]
pub struct Refusal {
    /// The stage that refused the deployment, which is the last that judged it.
    pub stage: Stage,
    /// Every reason that the stage found.
    pub reasons: Vec<Reason>,
}

/// A stage at which a deployment is judged, in the order in which the three judge it (deployments §3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "DeploymentStage")]
pub enum Stage {
    /// What the deployment was given: the workflows that it states and the manifests.
    Given,
    /// Each document alone, which the check reads beside the manifests.
    Alone,
    /// The workflows together, over what the deployment would leave. This build writes no refusal of this stage.
    Together,
}

/// A reason of a refusal, by its name in deployments §8, with the workflows that it is about and, where the page gives one, the manifest's kind or the check's finding.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[schemars(rename = "DeploymentReason")]
pub enum Reason {
    /// `name_twice`, item 1 of deployments §8: "two of the workflows that it states have one name".
    #[schemars(title = "NameTwice")]
    NameTwice {
        /// The name that two of the workflows have.
        workflows: Vec<WorkflowName>,
    },
    /// `digest_unknown`, item 2 of deployments §8: "a workflow is stated with a digest that is not written as §1 says, or that names no revision of that workflow".
    #[schemars(title = "DigestUnknown")]
    DigestUnknown {
        /// The workflow that is stated so.
        workflows: Vec<WorkflowName>,
    },
    /// `manifest_unasked`, item 3 of deployments §8: "a manifest is given of a kind and version that none of the documents it was given names, or of a kind that is kinegraph's own, or two are given of one kind and version".
    #[schemars(title = "ManifestUnasked")]
    ManifestUnasked {
        /// Empty: the reason is about a manifest, and about no workflow.
        workflows: Vec<WorkflowName>,
        /// The manifest's kind with its version, as a node writes them.
        kind: KindAndVersion,
    },
    /// `manifest_refused`, item 4 of deployments §8: "a manifest that the check refuses", with one of the check's findings.
    #[schemars(title = "ManifestRefused")]
    ManifestRefused {
        /// Empty: the reason is about a manifest, and about no workflow.
        workflows: Vec<WorkflowName>,
        /// The manifest's kind with its version, as a node writes them. It is left out in one case alone: where the manifest states no kind and version that can be read.
        #[serde(skip_serializing_if = "Option::is_none")]
        kind: Option<KindAndVersion>,
        /// One of the check's findings of the manifest.
        finding: Finding,
    },
    /// `document_refused`, item 5 of deployments §8: "a document that the check refuses, with the check's findings as the reasons": one reason for each finding.
    #[schemars(title = "DocumentRefused")]
    DocumentRefused {
        /// The workflow that the document names. It is empty in one case alone: where the document states no name that can be read.
        workflows: Vec<WorkflowName>,
        /// One of the check's findings of the document.
        finding: Finding,
    },
    /// `placeholder`, item 6 of deployments §8: "a document that holds a placeholder".
    #[schemars(title = "Placeholder")]
    Placeholder {
        /// The workflow that the document names.
        workflows: Vec<WorkflowName>,
    },
    /// `callee_not_live`, item 7 of deployments §8: "a call whose callee would not be live, or has no `on_call` trigger". This build writes none.
    #[schemars(title = "CalleeNotLive")]
    CalleeNotLive {
        /// The workflows that the reason is about.
        workflows: Vec<WorkflowName>,
    },
    /// `caller_unfit`, item 8 of deployments §8: "a caller that does not fit its callee: in its `arguments`, in a port that is no emit of the callee, in a read that the callee's interface does not type or that does not fit where it goes, or in a message edge whose `receive` is no receive of the callee or whose payload does not fit it". This build writes none.
    #[schemars(title = "CallerUnfit")]
    CallerUnfit {
        /// The workflows that the reason is about.
        workflows: Vec<WorkflowName>,
    },
    /// `call_port_cap`, item 9 of deployments §8: "a call inside a region with a port for an emit whose `cap` is above 1". This build writes none.
    #[schemars(title = "CallPortCap")]
    CallPortCap {
        /// The workflows that the reason is about.
        workflows: Vec<WorkflowName>,
    },
    /// `call_cycle`, item 10 of deployments §8: "calls that make a cycle". This build writes none.
    #[schemars(title = "CallCycle")]
    CallCycle {
        /// The workflows that the reason is about.
        workflows: Vec<WorkflowName>,
    },
    /// `slug_twice`, item 11 of deployments §8: "two triggers with one slug". This build writes none.
    #[schemars(title = "SlugTwice")]
    SlugTwice {
        /// The workflows that the reason is about.
        workflows: Vec<WorkflowName>,
    },
}
