// SPDX-License-Identifier: Apache-2.0
//! A deployment that is not made, with why: the stage that refused it and each reason of that stage (deployments §3, §8; API §7.2).
//!
//! A refusal is written with `stage` and `reasons`, by the names that the deployments page gives both. Each reason holds `reason`, its name, and `workflows`, the names of those that it is about, a list that is empty where it is about none, or about a document that states no name that can be read; `kind`, where it is about a manifest; and `finding`, where the check made it (API §7.2). A refusal is one case for each stage, and each case holds that stage's own reasons, a closed sum of its own, as §8 lists them: so no refusal holds a reason of another stage. How many reasons a refusal holds, and how many workflows each reason names, the schema states and the writer keeps. A deployment that is refused is the problem `deployment_refused`, whose `details` are its refusal. Their names in a schema carry the context's word, `Deployment`, since they stand beside the server's own reasons there.

use graphs::{Finding, KindAndVersion, WorkflowName};
use own_members::own_members_only;
use schemars::JsonSchema;
use serde::Serialize;

/// A deployment that is not made: the stage that refused it, which is the last that judged it, and every reason that the stage found (deployments §3, §8). The schema states that there is at least one, and the writer keeps it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "stage", rename_all = "snake_case")]
#[schemars(rename = "DeploymentRefusal")]
pub enum Refusal {
    /// Refused at the first stage, `given`: what the deployment was given, the workflows that it states and the manifests.
    #[schemars(title = "DeploymentGivenRefusal")]
    Given {
        /// Every reason that the stage found: the schema states at least one, and the writer keeps it.
        #[schemars(length(min = 1))]
        reasons: Vec<GivenReason>,
    },
    /// Refused at the second stage, `alone`: each document alone, which the check reads beside the manifests.
    #[schemars(title = "DeploymentAloneRefusal")]
    Alone {
        /// Every reason that the stage found: the schema states at least one, and the writer keeps it.
        #[schemars(length(min = 1))]
        reasons: Vec<AloneReason>,
    },
    /// Refused at the third stage, `together`: the workflows together, over what the deployment would leave.
    #[schemars(title = "DeploymentTogetherRefusal")]
    Together {
        /// Every reason that the stage found: the schema states at least one, and the writer keeps it.
        #[schemars(length(min = 1))]
        reasons: Vec<TogetherReason>,
    },
}

/// A reason of the first stage, `given`, by its name in deployments §8 (items 1 to 4). The schema of each reason refuses a member that only another reason holds, so that a `name_twice` with a `kind` does not pass.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[schemars(rename = "DeploymentGivenReason", transform = own_members_only)]
pub enum GivenReason {
    /// `name_twice`, item 1 of deployments §8: "two of the workflows that it states have one name".
    #[schemars(title = "DeploymentNameTwice")]
    NameTwice {
        /// The name that two of the workflows have: the schema states exactly one, and the writer keeps it.
        #[schemars(length(min = 1, max = 1))]
        workflows: Vec<WorkflowName>,
    },
    /// `digest_unknown`, item 2 of deployments §8: "a workflow is stated with a digest that is not written as §1 says, or that names no revision of that workflow".
    #[schemars(title = "DeploymentDigestUnknown")]
    DigestUnknown {
        /// The workflow that is stated so: the schema states exactly one, and the writer keeps it.
        #[schemars(length(min = 1, max = 1))]
        workflows: Vec<WorkflowName>,
    },
    /// `manifest_unasked`, item 3 of deployments §8: "a manifest is given of a kind and version that none of the documents it was given names, or of a kind that is kinegraph's own, or two are given of one kind and version".
    #[schemars(title = "DeploymentManifestUnasked")]
    ManifestUnasked {
        /// Empty: the reason is about a manifest, and about no workflow. The schema states none, and the writer keeps it.
        #[schemars(length(max = 0))]
        workflows: Vec<WorkflowName>,
        /// The manifest's kind with its version, as a node writes them.
        kind: KindAndVersion,
    },
    /// `manifest_refused`, item 4 of deployments §8: "a manifest that the check refuses", with one of the check's findings.
    #[schemars(title = "DeploymentManifestRefused")]
    ManifestRefused {
        /// Empty: the reason is about a manifest, and about no workflow. The schema states none, and the writer keeps it.
        #[schemars(length(max = 0))]
        workflows: Vec<WorkflowName>,
        /// The manifest's kind with its version, as a node writes them. It is left out in one case alone: where the manifest states no kind and version that can be read.
        #[serde(skip_serializing_if = "Option::is_none")]
        kind: Option<KindAndVersion>,
        /// One of the check's findings of the manifest.
        finding: Finding,
    },
}

/// A reason of the second stage, `alone`, by its name in deployments §8 (items 5 and 6). The schema of each reason refuses a member that only another reason holds, so that a `placeholder` with a `finding` does not pass.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[schemars(rename = "DeploymentAloneReason", transform = own_members_only)]
pub enum AloneReason {
    /// `document_refused`, item 5 of deployments §8: "a document that the check refuses, with the check's findings as the reasons": one reason for each finding.
    #[schemars(title = "DeploymentDocumentRefused")]
    DocumentRefused {
        /// The workflow that the document names, or none where the document states no name that can be read: the schema states none or one, and the writer keeps it.
        #[schemars(length(max = 1))]
        workflows: Vec<WorkflowName>,
        /// One of the check's findings of the document.
        finding: Finding,
    },
    /// `placeholder`, item 6 of deployments §8: "a document that holds a placeholder".
    #[schemars(title = "DeploymentPlaceholder")]
    Placeholder {
        /// The workflow that the document names: the schema states exactly one, and the writer keeps it.
        #[schemars(length(min = 1, max = 1))]
        workflows: Vec<WorkflowName>,
    },
}

/// A reason of the third stage, `together`, by its name in deployments §8 (items 7 to 11).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[schemars(rename = "DeploymentTogetherReason")]
pub enum TogetherReason {
    /// `callee_not_live`, item 7 of deployments §8: "a call whose callee would not be live, or has no `on_call` trigger".
    #[schemars(title = "DeploymentCalleeNotLive")]
    CalleeNotLive {
        /// The workflows that the reason is about: the schema states at least one, and the writer keeps it.
        #[schemars(length(min = 1))]
        workflows: Vec<WorkflowName>,
    },
    /// `caller_unfit`, item 8 of deployments §8: "a caller that does not fit its callee: in its `arguments`, in a port that is no emit of the callee, in a read that the callee's interface does not type or that does not fit where it goes, or in a message edge whose `receive` is no receive of the callee or whose payload does not fit it".
    #[schemars(title = "DeploymentCallerUnfit")]
    CallerUnfit {
        /// The workflows that the reason is about: the schema states at least one, and the writer keeps it.
        #[schemars(length(min = 1))]
        workflows: Vec<WorkflowName>,
    },
    /// `call_port_cap`, item 9 of deployments §8: "a call inside a region with a port for an emit whose `cap` is above 1".
    #[schemars(title = "DeploymentCallPortCap")]
    CallPortCap {
        /// The workflows that the reason is about: the schema states at least one, and the writer keeps it.
        #[schemars(length(min = 1))]
        workflows: Vec<WorkflowName>,
    },
    /// `call_cycle`, item 10 of deployments §8: "calls that make a cycle".
    #[schemars(title = "DeploymentCallCycle")]
    CallCycle {
        /// The workflows that the reason is about: the schema states at least one, and the writer keeps it.
        #[schemars(length(min = 1))]
        workflows: Vec<WorkflowName>,
    },
    /// `slug_twice`, item 11 of deployments §8: "two triggers with one slug".
    #[schemars(title = "DeploymentSlugTwice")]
    SlugTwice {
        /// The workflows that the reason is about: the schema states at least one, and the writer keeps it.
        #[schemars(length(min = 1))]
        workflows: Vec<WorkflowName>,
    },
}
