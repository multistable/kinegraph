// SPDX-License-Identifier: Apache-2.0
//! Values of the calls' types, each with what may be left out left out and each with every member given, and how a value is written as JSON.

use std::num::NonZeroU32;

use std::collections::BTreeMap;

use graphs::{Digest, Instant, KindAndVersion, Name, WorkflowName};
use kinegraph_releases::{
    Change, Deploy, DeployReply, Deployment, Differs, Labels, PlanReply, RevisionBody,
    RevisionReply, StatedWorkflow, Workflow, WorkflowsBody, WorkflowsReply,
};
use serde_json::{Map, Value, json};

/// Returns what a value writes as JSON, or null where it cannot be written.
pub(crate) fn written<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

/// Returns the object that `value` is, or an empty one where it is none.
fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(object) => object,
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
            Map::new()
        }
    }
}

/// The text of the digest that the values name first.
pub(crate) const FIRST: &str =
    "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// The text of the digest that the values name second.
pub(crate) const SECOND: &str =
    "sha256:fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

/// Returns the digest that `text` writes, or none where it writes none.
fn digest(text: &str) -> Option<Digest> {
    text.parse().ok()
}

/// Returns the workflow's name `name`.
fn workflow(name: &str) -> WorkflowName {
    WorkflowName::written(name).unwrap()
}

/// Returns a document of the workflow `refunds`, as a JSON object.
pub(crate) fn document() -> Map<String, Value> {
    object(json!({
        "kinegraph": 1,
        "name": "refunds",
        "nodes": [{"id": "start", "kind": "on_start@1"}],
        "edges": [],
    }))
}

/// Returns the manifest of the kind `shop.refund@1`, as a JSON object.
pub(crate) fn manifest() -> Map<String, Value> {
    object(json!({"manifest": 1, "kind": "shop.refund", "version": "1", "shape": "effect"}))
}

/// Returns a `deploy` that states one workflow by its document, and gives no manifest.
pub(crate) fn bare_deploy() -> Deploy {
    Deploy {
        workflows: vec![StatedWorkflow::Document {
            document: document(),
        }],
        manifests: None,
        prune: None,
        labels: None,
        evidence: None,
    }
}

/// Returns a `deploy` with every member given: one workflow by its document, one by its name and a revision's digest written as no digest is, one manifest, `prune`, one label, and evidence.
pub(crate) fn deploy() -> Deploy {
    Deploy {
        workflows: vec![
            StatedWorkflow::Document {
                document: document(),
            },
            StatedWorkflow::Revision {
                name: workflow("orders"),
                revision: "sha256:NOT-A-DIGEST".to_owned(),
            },
        ],
        manifests: Some(vec![manifest()]),
        prune: Some(true),
        labels: Some(labels()),
        evidence: Some(evidence()),
    }
}

/// Returns what a deployment answers that added one workflow and changed another, or none where a digest of the values is written as none is.
pub(crate) fn deploy_reply() -> Option<DeployReply> {
    Some(DeployReply {
        number: NonZeroU32::MIN.saturating_add(1),
        changes: vec![
            Change::Changed {
                workflow: workflow("orders"),
                revision: digest(SECOND)?,
                differs: Differs {
                    nodes: vec![Name("refund".to_owned())],
                    fields: vec!["edges".to_owned()],
                    kinds: vec![KindAndVersion("shop.refund@1".to_owned())],
                },
            },
            Change::Added {
                workflow: workflow("refunds"),
                revision: digest(FIRST)?,
            },
        ],
    })
}

/// Returns the labels of one name, `commit`, with its text.
pub(crate) fn labels() -> Labels {
    Labels::new(BTreeMap::from([(
        "commit".parse().unwrap(),
        "4fc4313".to_owned(),
    )]))
    .unwrap()
}

/// Returns evidence of one scenario that passed, as a JSON object.
pub(crate) fn evidence() -> Map<String, Value> {
    object(json!({"scenarios": [{"name": "refund", "passed": true}]}))
}

/// Returns the instant at which the values' deployment was made.
fn made_at() -> Instant {
    "2026-12-27T09:30:00.5Z".parse().unwrap()
}

/// Returns a deployment read back with every member that may be left out given: labels, evidence, and a change of each of the three kinds, or none where a digest of the values is written as none is.
pub(crate) fn deployment() -> Option<Deployment> {
    Some(Deployment {
        number: NonZeroU32::MIN.saturating_add(2),
        made_by: "listed:ci".to_owned(),
        made_at: made_at(),
        prune: true,
        labels: labels(),
        evidence: Some(evidence()),
        changes: vec![
            Change::Added {
                workflow: workflow("invoices"),
                revision: digest(FIRST)?,
            },
            Change::Retired {
                workflow: workflow("orders"),
            },
            Change::Changed {
                workflow: workflow("refunds"),
                revision: digest(SECOND)?,
                differs: Differs {
                    nodes: Vec::new(),
                    fields: vec!["output".to_owned()],
                    kinds: Vec::new(),
                },
            },
        ],
    })
}

/// Returns a deployment read back that was given no label and no evidence, did not prune and changed nothing.
pub(crate) fn bare_deployment() -> Deployment {
    Deployment {
        number: NonZeroU32::MIN,
        made_by: "dev".to_owned(),
        made_at: made_at(),
        prune: false,
        labels: Labels::default(),
        evidence: None,
        changes: Vec::new(),
    }
}

/// Returns a deployment read back that was given evidence of no member.
pub(crate) fn empty_evidence_deployment() -> Deployment {
    Deployment {
        evidence: Some(Map::new()),
        ..bare_deployment()
    }
}

/// Returns what a plan answers whose deployment would retire one workflow.
pub(crate) fn plan_changes() -> PlanReply {
    PlanReply::Changes {
        changes: vec![Change::Retired {
            workflow: workflow("orders"),
        }],
    }
}

/// Returns what a deployment answers that changed nothing.
pub(crate) fn unchanged_reply() -> DeployReply {
    DeployReply {
        number: NonZeroU32::MIN,
        changes: Vec::new(),
    }
}

/// Returns a `workflows` with what may be left out left out.
pub(crate) fn bare_workflows_body() -> WorkflowsBody {
    WorkflowsBody {
        limit: None,
        after: None,
    }
}

/// Returns a `workflows` with every member given.
pub(crate) fn workflows_body() -> WorkflowsBody {
    WorkflowsBody {
        limit: Some(100),
        after: Some("next-1".to_owned()),
    }
}

/// Returns what `workflows` answers with one workflow live and one retired, and more to follow, or none where a digest of the values is written as none is.
pub(crate) fn workflows_reply() -> Option<WorkflowsReply> {
    Some(WorkflowsReply {
        items: vec![
            Workflow {
                name: workflow("orders"),
                revision: None,
            },
            Workflow {
                name: workflow("refunds"),
                revision: Some(digest(FIRST)?),
            },
        ],
        next: Some("next-1".to_owned()),
    })
}

/// Returns what `workflows` answers with no workflow and none to follow.
pub(crate) fn empty_workflows_reply() -> WorkflowsReply {
    WorkflowsReply {
        items: Vec::new(),
        next: None,
    }
}

/// Returns a `revision` that names the first digest of the workflow `refunds`, or none where that digest is written as none is.
pub(crate) fn revision_body() -> Option<RevisionBody> {
    Some(RevisionBody {
        workflow: workflow("refunds"),
        revision: digest(FIRST)?,
    })
}

/// Returns what a deployment answers that changed one workflow in one node alone, so that two of the lists of what differs are empty, or none where a digest of the values is written as none is.
pub(crate) fn node_only_reply() -> Option<DeployReply> {
    Some(DeployReply {
        number: NonZeroU32::MIN,
        changes: vec![Change::Changed {
            workflow: workflow("orders"),
            revision: digest(FIRST)?,
            differs: Differs {
                nodes: vec![Name("refund".to_owned())],
                fields: Vec::new(),
                kinds: Vec::new(),
            },
        }],
    })
}

/// Returns what a deployment answers that changed one workflow in one field of its document alone, so that no node differs, or none where a digest of the values is written as none is.
pub(crate) fn field_only_reply() -> Option<DeployReply> {
    Some(DeployReply {
        number: NonZeroU32::MIN,
        changes: vec![Change::Changed {
            workflow: workflow("orders"),
            revision: digest(SECOND)?,
            differs: Differs {
                nodes: Vec::new(),
                fields: vec!["output".to_owned()],
                kinds: Vec::new(),
            },
        }],
    })
}

/// Returns what `revision` answers for a revision of a document that names only kinegraph's own kinds, which holds no manifest.
pub(crate) fn bare_revision_reply() -> RevisionReply {
    RevisionReply {
        document: document(),
        manifests: Vec::new(),
    }
}

/// Returns what `revision` answers for a revision with one manifest.
pub(crate) fn revision_reply() -> RevisionReply {
    RevisionReply {
        document: document(),
        manifests: vec![manifest()],
    }
}
