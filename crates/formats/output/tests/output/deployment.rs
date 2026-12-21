// SPDX-License-Identifier: Apache-2.0
//! A deployment's refusal, against the definitions that the problem's schema publishes for it: its stage, each of its reasons with what it carries, and the check's finding.

use graphs::{Finding, KindAndVersion, WorkflowName};
use kinegraph_output::{Problem, Reason as ServerReason, Refusal as ServerRefusal, generated};
use pointer::Pointer;
use releases::{Reason, Refusal, Stage};
use serde_json::{Value, json};

use crate::schemas::{complaints_at, complaints_of_at};

/// Where the crate writes the schema of a problem.
const SCHEMA: &str = "contracts/schemas/problem.v1.json";

/// The three stages, in the order of deployments §3.
const STAGES: [Stage; 3] = [Stage::Given, Stage::Alone, Stage::Together];

/// Returns a workflow's name.
fn workflow(name: &str) -> WorkflowName {
    WorkflowName(name.to_owned())
}

/// Returns a finding of the check at the root of what it is of.
fn finding() -> Finding {
    Finding {
        at: Pointer::root().key("nodes"),
        message: "Give `nodes` a list of nodes.".to_owned(),
    }
}

/// Returns each case of a reason, in the order of deployments §8, each with every member that it may carry, and then those that may leave one out without it.
fn cases() -> Vec<Reason> {
    let two = || vec![workflow("caller"), workflow("callee")];
    let kind = || KindAndVersion("shop.refund@1".to_owned());
    vec![
        Reason::NameTwice {
            workflows: vec![workflow("refund")],
        },
        Reason::DigestUnknown {
            workflows: vec![workflow("refund")],
        },
        Reason::ManifestUnasked {
            workflows: Vec::new(),
            kind: kind(),
        },
        Reason::ManifestRefused {
            workflows: Vec::new(),
            kind: Some(kind()),
            finding: finding(),
        },
        Reason::DocumentRefused {
            workflows: vec![workflow("refund")],
            finding: finding(),
        },
        Reason::Placeholder {
            workflows: vec![workflow("refund")],
        },
        Reason::CalleeNotLive { workflows: two() },
        Reason::CallerUnfit { workflows: two() },
        Reason::CallPortCap {
            workflows: vec![workflow("caller")],
        },
        Reason::CallCycle { workflows: two() },
        Reason::SlugTwice { workflows: two() },
        Reason::ManifestRefused {
            workflows: Vec::new(),
            kind: None,
            finding: finding(),
        },
        Reason::DocumentRefused {
            workflows: Vec::new(),
            finding: finding(),
        },
    ]
}

/// Returns the name that deployments §8 gives a reason, each case named by a match that a case added would fail to build.
const fn name(reason: &Reason) -> &'static str {
    match reason {
        Reason::NameTwice { workflows: _ } => "name_twice",
        Reason::DigestUnknown { workflows: _ } => "digest_unknown",
        Reason::ManifestUnasked {
            workflows: _,
            kind: _,
        } => "manifest_unasked",
        Reason::ManifestRefused {
            workflows: _,
            kind: _,
            finding: _,
        } => "manifest_refused",
        Reason::DocumentRefused {
            workflows: _,
            finding: _,
        } => "document_refused",
        Reason::Placeholder { workflows: _ } => "placeholder",
        Reason::CalleeNotLive { workflows: _ } => "callee_not_live",
        Reason::CallerUnfit { workflows: _ } => "caller_unfit",
        Reason::CallPortCap { workflows: _ } => "call_port_cap",
        Reason::CallCycle { workflows: _ } => "call_cycle",
        Reason::SlugTwice { workflows: _ } => "slug_twice",
    }
}

/// Returns what a value writes as JSON, or null where it cannot be written.
fn written<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

/// Returns the schema of a problem that the crate generates, or null where it generates none.
fn problem_schema() -> Value {
    (generated().into_iter())
        .find(|file| file.path == SCHEMA)
        .and_then(|file| serde_json::from_str(&file.text).ok())
        .unwrap_or(Value::Null)
}

/// Each stage is written as its name in deployments §8, and each reason as its name with `workflows` and what else it carries, which the published definition of a deployment's refusal takes.
///
/// Scenario: each of the three stages, and each of the eleven reasons, with every member that it may carry and then, for `manifest_refused` and `document_refused`, with what it may leave out left out, is written in a refusal and validated against the definition `DeploymentRefusal` of the problem's schema, read alone.
///
/// Expected behavior:
/// - the stages are written `given`, `alone` and `together`;
/// - each reason writes `reason`, its name, and `workflows`, an empty list among them, and `kind` and `finding` only where its case holds them;
/// - each refusal passes the definition.
#[test]
fn each_case_is_written_as_the_published_definition_takes_it() {
    let stages: Vec<Value> = STAGES.iter().map(written).collect();

    assert_eq!(stages, [json!("given"), json!("alone"), json!("together")]);
    for reason in cases() {
        let reason_written = written(&reason);
        let members: Vec<&String> = reason_written.as_object().unwrap().keys().collect();
        let expected: &[&str] = match &reason {
            Reason::ManifestUnasked {
                workflows: _,
                kind: _,
            } => &["reason", "workflows", "kind"],
            Reason::ManifestRefused {
                workflows: _,
                kind: Some(_),
                finding: _,
            } => &["reason", "workflows", "kind", "finding"],
            Reason::ManifestRefused {
                workflows: _,
                kind: None,
                finding: _,
            }
            | Reason::DocumentRefused {
                workflows: _,
                finding: _,
            } => &["reason", "workflows", "finding"],
            Reason::NameTwice { workflows: _ }
            | Reason::DigestUnknown { workflows: _ }
            | Reason::Placeholder { workflows: _ }
            | Reason::CalleeNotLive { workflows: _ }
            | Reason::CallerUnfit { workflows: _ }
            | Reason::CallPortCap { workflows: _ }
            | Reason::CallCycle { workflows: _ }
            | Reason::SlugTwice { workflows: _ } => &["reason", "workflows"],
        };

        assert_eq!(reason_written["reason"], name(&reason));
        assert!(reason_written["workflows"].is_array(), "{reason_written}");
        assert_eq!(members, expected, "{reason_written}");
        for stage in STAGES {
            let refusal = written(&Refusal {
                stage,
                reasons: vec![reason.clone()],
            });

            assert_eq!(
                complaints_of_at(SCHEMA, "DeploymentRefusal", &refusal),
                Ok(Vec::new()),
                "{refusal}"
            );
        }
    }
}

/// A refusal of the third stage, with one of its reasons, passes the published definition, though no writer of this build makes one: the closed set of stages and of reasons is the pages', not the build's.
///
/// Scenario: a refusal at `together`, with `call_cycle` about two workflows, is written and validated against `DeploymentRefusal`.
///
/// Expected behavior:
/// - it is written with the stage `together` and the reason `call_cycle`, with its two workflows;
/// - it passes the definition.
#[test]
fn a_refusal_of_the_third_stage_passes_though_this_build_writes_none() {
    let refusal = written(&Refusal {
        stage: Stage::Together,
        reasons: vec![Reason::CallCycle {
            workflows: vec![workflow("callee"), workflow("caller")],
        }],
    });

    assert_eq!(
        refusal,
        json!({"stage": "together", "reasons": [{"reason": "call_cycle", "workflows": ["callee", "caller"]}]})
    );
    assert_eq!(
        complaints_of_at(SCHEMA, "DeploymentRefusal", &refusal),
        Ok(Vec::new())
    );
}

/// What no case writes is not taken by the published definition: a stage or a reason that the pages do not name, a reason without `workflows`, a manifest's reason without what it must carry, a finding without its sentence, and a name that is no workflow's.
///
/// Scenario: eight refusals, each a written refusal with one fault, are validated against `DeploymentRefusal`.
///
/// Expected behavior:
/// - each has at least one complaint.
#[test]
fn what_no_case_writes_is_not_taken() {
    let found = json!({"at": "/nodes", "message": "Give `nodes` a list of nodes."});
    let refused = |stage: &str, reason: Value| json!({"stage": stage, "reasons": [reason]});
    let faults = [
        refused(
            "later",
            json!({"reason": "name_twice", "workflows": ["refund"]}),
        ),
        refused(
            "given",
            json!({"reason": "name_thrice", "workflows": ["refund"]}),
        ),
        refused("given", json!({"reason": "name_twice"})),
        refused(
            "given",
            json!({"reason": "manifest_unasked", "workflows": []}),
        ),
        refused(
            "given",
            json!({"reason": "manifest_refused", "workflows": []}),
        ),
        refused(
            "alone",
            json!({"reason": "document_refused", "workflows": ["refund"]}),
        ),
        refused(
            "alone",
            json!({"reason": "document_refused", "workflows": ["refund"], "finding": {"at": "/nodes"}}),
        ),
        refused(
            "given",
            json!({"reason": "name_twice", "workflows": ["Refund"]}),
        ),
    ];
    for fault in &faults {
        let complaints = complaints_of_at(SCHEMA, "DeploymentRefusal", fault).unwrap();

        assert!(!complaints.is_empty(), "{fault}");
    }
    let whole = refused(
        "alone",
        json!({"reason": "document_refused", "workflows": ["refund"], "finding": found}),
    );
    assert_eq!(
        complaints_of_at(SCHEMA, "DeploymentRefusal", &whole),
        Ok(Vec::new())
    );
}

/// A refused deployment is the problem `deployment_refused`, of status 422 and the class `refused`, whose details are its refusal, and the problem passes its schema.
///
/// Scenario: a refusal at `alone`, with a document refused for one finding, is made into a problem and written.
///
/// Expected behavior:
/// - the problem's reason, status and class are `deployment_refused`, 422 and `refused`;
/// - its details are the refusal as it writes itself, with `stage` and `reasons` alone;
/// - it passes the problem's schema.
#[test]
fn a_refused_deployment_is_the_problem_deployment_refused() {
    let refusal = Refusal {
        stage: Stage::Alone,
        reasons: vec![Reason::DocumentRefused {
            workflows: vec![workflow("refund")],
            finding: finding(),
        }],
    };

    let problem = written(&Problem::from(ServerRefusal::DeploymentRefused(
        refusal.clone(),
    )));

    assert_eq!(
        (&problem["reason"], &problem["status"], &problem["code"]),
        (&json!("deployment_refused"), &json!(422), &json!("refused"))
    );
    assert_eq!(problem["details"], written(&refusal));
    assert_eq!(
        ServerRefusal::DeploymentRefused(refusal).reason(),
        ServerReason::DeploymentRefused
    );
    assert_eq!(complaints_at(SCHEMA, &problem), Ok(Vec::new()));
}

/// The definitions carry the context's word where they stand beside the server's own reasons, and the problem of `deployment_refused` refers to the refusal's.
///
/// Scenario: the problem's schema that the crate generates is read.
///
/// Expected behavior:
/// - it defines `DeploymentRefusal`, `DeploymentStage`, `DeploymentReason` and `Finding`, and no `Refusal`, `Stage` or `Reason`;
/// - the details of `deployment_refused` refer to `DeploymentRefusal`;
/// - `DeploymentStage` is the three names, and `DeploymentReason` is one of eleven cases, each titled, whose `reason` is the eleven names of deployments §8 in its order.
#[test]
fn the_definitions_carry_the_context_s_word() {
    let schema = problem_schema();
    let defs = &schema["$defs"];
    let details = (schema["allOf"].as_array().into_iter().flatten())
        .find(|item| item["if"]["properties"]["reason"]["const"] == "deployment_refused")
        .map(|item| item["then"]["properties"]["details"].clone());
    let stages: Vec<Value> = (defs["DeploymentStage"]["oneOf"]
        .as_array()
        .into_iter()
        .flatten())
    .map(|stage| stage["const"].clone())
    .collect();
    let reasons = defs["DeploymentReason"]["oneOf"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let names: Vec<Value> = (reasons.iter())
        .map(|reason| reason["properties"]["reason"]["const"].clone())
        .collect();
    let expected: Vec<Value> = cases()
        .iter()
        .take(11)
        .map(|case| json!(name(case)))
        .collect();

    for defined in [
        "DeploymentRefusal",
        "DeploymentStage",
        "DeploymentReason",
        "Finding",
    ] {
        assert!(defs.get(defined).is_some(), "{defined}");
    }
    for other in ["Refusal", "Stage", "Reason"] {
        assert!(defs.get(other).is_none(), "{other}");
    }
    assert_eq!(details, Some(json!({"$ref": "#/$defs/DeploymentRefusal"})));
    assert_eq!(stages, STAGES.iter().map(written).collect::<Vec<_>>());
    assert_eq!(names, expected);
    assert!(reasons.iter().all(|reason| reason["title"].is_string()));
}
