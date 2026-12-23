// SPDX-License-Identifier: Apache-2.0
//! A deployment's refusal against the definitions that the problem's schema publishes for it: each case of a stage with that stage's own reasons, what each requires, and the check's finding. What each case writes is held by the tests of releases and of graphs.

use kinegraph_output::{Problem, Reason as ServerReason, Refusal as ServerRefusal, generated};
use kinegraph_releases::{AloneReason, Refusal};
use serde_json::{Value, json};

use crate::refusals::refusals;
use crate::schemas::{complaints_at, complaints_of_at};
use crate::worker_values::written;

/// Where the crate writes the schema of a problem.
const SCHEMA: &str = "contracts/schemas/problem.v1.json";

/// The definition of a deployment's refusal in the problem's schema.
const REFUSAL: &str = "DeploymentRefusal";

/// The titles of the three cases of a refusal, a case for each stage in the order of deployments §3, each with the name of its stage.
const STAGES: [(&str, &str); 3] = [
    ("DeploymentGivenRefusal", "given"),
    ("DeploymentAloneRefusal", "alone"),
    ("DeploymentTogetherRefusal", "together"),
];

/// The definitions of each stage's reasons, with the title and the name of each of its reasons, in the order of deployments §8.
const REASONS: [(&str, &[(&str, &str)]); 3] = [
    (
        "DeploymentGivenReason",
        &[
            ("DeploymentNameTwice", "name_twice"),
            ("DeploymentDigestUnknown", "digest_unknown"),
            ("DeploymentManifestUnasked", "manifest_unasked"),
            ("DeploymentManifestRefused", "manifest_refused"),
        ],
    ),
    (
        "DeploymentAloneReason",
        &[
            ("DeploymentDocumentRefused", "document_refused"),
            ("DeploymentPlaceholder", "placeholder"),
        ],
    ),
    (
        "DeploymentTogetherReason",
        &[
            ("DeploymentCalleeNotLive", "callee_not_live"),
            ("DeploymentCallerUnfit", "caller_unfit"),
            ("DeploymentCallPortCap", "call_port_cap"),
            ("DeploymentCallCycle", "call_cycle"),
            ("DeploymentSlugTwice", "slug_twice"),
        ],
    ),
];

/// Returns the complaints of the published definition of a deployment's refusal about a value.
fn complaints(value: &Value) -> Vec<String> {
    complaints_of_at(SCHEMA, REFUSAL, value).unwrap_or_else(|error| vec![error])
}

/// Returns the schema of a problem that the crate generates, or null where it generates none.
fn problem_schema() -> Value {
    (generated().into_iter())
        .find(|file| file.path == SCHEMA)
        .and_then(|file| serde_json::from_str(&file.text).ok())
        .unwrap_or(Value::Null)
}

/// Returns `value` with the member `member` of the object at `at` taken out.
fn without(value: &Value, at: &str, member: &str) -> Value {
    let mut changed = value.clone();
    if let Some(object) = changed.pointer_mut(at).and_then(Value::as_object_mut) {
        object.remove(member);
    }
    changed
}

/// Each refusal that releases writes passes the published definition, alone and with every reason of its stage at once.
///
/// Scenario: the thirteen refusals of the tests' values, one for each of the eleven reasons under its own stage and two that leave out what they may, are written and validated against `DeploymentRefusal`, read alone; then, for each stage, one refusal that holds every reason of the thirteen that is of that stage.
///
/// Expected behavior:
/// - each has no complaint.
#[test]
fn each_written_refusal_passes_the_published_definition() {
    let all: Vec<Value> = refusals().iter().map(written).collect();

    for refusal in &all {
        assert_eq!(complaints(refusal), Vec::<String>::new(), "{refusal}");
    }
    for (_, stage) in STAGES {
        let reasons: Vec<Value> = (all.iter())
            .filter(|refusal| refusal["stage"] == stage)
            .flat_map(|refusal| refusal["reasons"].as_array().cloned().unwrap_or_default())
            .collect();
        let whole = json!({"stage": stage, "reasons": reasons});

        assert_eq!(complaints(&whole), Vec::<String>::new(), "{whole}");
    }
}

/// Each member that a written refusal holds is required, but a manifest's `kind`, which `manifest_refused` may leave out: a refusal without its stage or its reasons, a reason without any member that it writes, and a finding without `at` or `message`, is not taken.
///
/// Scenario: from each of the thirteen written refusals, each member that it writes is taken out, one at a time: `stage` and `reasons`, then each member of its reason, then `at` and `message` of its finding where it has one; `kind` of `manifest_refused` alone is left in.
///
/// Expected behavior:
/// - each refusal with a member taken out has a complaint.
#[test]
fn each_member_that_a_case_writes_is_required() {
    for refusal in refusals().iter().map(written) {
        let mut taken = vec![
            without(&refusal, "", "stage"),
            without(&refusal, "", "reasons"),
        ];
        let reason = &refusal["reasons"][0];
        let optional = |member: &str| reason["reason"] == "manifest_refused" && member == "kind";
        for member in reason
            .as_object()
            .into_iter()
            .flat_map(|object| object.keys())
        {
            if !optional(member) {
                taken.push(without(&refusal, "/reasons/0", member));
            }
        }
        if reason.get("finding").is_some() {
            for member in ["at", "message"] {
                taken.push(without(&refusal, "/reasons/0/finding", member));
            }
        }

        for value in &taken {
            assert!(!complaints(value).is_empty(), "{value}");
        }
    }
}

/// What the pages do not allow is not taken: a stage or a reason that they do not name, a refusal with no reason, a reason under a stage that does not give it, a reason about workflows that names none, a reason about one workflow that names two, a manifest's reason that names one, a document's reason that names two, a name that is no workflow's, a kind with no version, and a member that another reason of the stage holds and the reason does not.
///
/// Scenario: nineteen refusals, each with one such fault, are validated against `DeploymentRefusal`: a stage and a reason that the pages do not name; no reason; a reason under a stage that does not give it, `call_cycle` under `given`, `name_twice` under `alone` and `document_refused` under `together`; `name_twice`, `digest_unknown`, `placeholder` and `call_cycle` naming no workflow; `name_twice`, `digest_unknown` and `placeholder` naming two; `manifest_unasked` and `manifest_refused` naming one; `document_refused` naming two; a name with a capital; `manifest_unasked` with a kind and no version; and `name_twice` with a `kind`, which only `manifest_unasked` and `manifest_refused` hold.
///
/// Expected behavior:
/// - each has at least one complaint.
#[test]
fn what_the_pages_do_not_allow_is_not_taken() {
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
        json!({"stage": "given", "reasons": []}),
        refused(
            "given",
            json!({"reason": "call_cycle", "workflows": ["refund"]}),
        ),
        refused(
            "alone",
            json!({"reason": "name_twice", "workflows": ["refund"]}),
        ),
        refused(
            "together",
            json!({"reason": "document_refused", "workflows": ["refund"], "finding": found}),
        ),
        refused("given", json!({"reason": "name_twice", "workflows": []})),
        refused(
            "given",
            json!({"reason": "digest_unknown", "workflows": []}),
        ),
        refused("alone", json!({"reason": "placeholder", "workflows": []})),
        refused("together", json!({"reason": "call_cycle", "workflows": []})),
        refused(
            "given",
            json!({"reason": "name_twice", "workflows": ["refund", "orders"]}),
        ),
        refused(
            "given",
            json!({"reason": "digest_unknown", "workflows": ["refund", "orders"]}),
        ),
        refused(
            "alone",
            json!({"reason": "placeholder", "workflows": ["refund", "orders"]}),
        ),
        refused(
            "given",
            json!({"reason": "manifest_unasked", "workflows": ["refund"], "kind": "shop.refund@1"}),
        ),
        refused(
            "given",
            json!({"reason": "manifest_refused", "workflows": ["refund"], "finding": found}),
        ),
        refused(
            "alone",
            json!({"reason": "document_refused", "workflows": ["refund", "orders"], "finding": found}),
        ),
        refused(
            "given",
            json!({"reason": "name_twice", "workflows": ["Refund"]}),
        ),
        refused(
            "given",
            json!({"reason": "manifest_unasked", "workflows": [], "kind": "refund"}),
        ),
        refused(
            "given",
            json!({"reason": "name_twice", "workflows": ["refund"], "kind": "shop.refund@1"}),
        ),
    ];

    for fault in &faults {
        assert!(!complaints(fault).is_empty(), "{fault}");
    }
}

/// A refused deployment is the problem `deployment_refused`, of status 422 and the class `refused`, whose details are its refusal, and the problem passes its schema.
///
/// Scenario: a refusal at `alone`, with a document refused for one finding, is made into a problem and written.
///
/// Expected behavior:
/// - the problem's reason, status and class are `deployment_refused`, 422 and `refused`;
/// - its details are the refusal as it writes itself;
/// - it passes the problem's schema.
#[test]
fn a_refused_deployment_is_the_problem_deployment_refused() {
    let refusal = (refusals().into_iter())
        .find(|refusal| {
            matches!(
                refusal,
                Refusal::Alone { reasons } if matches!(reasons.first(), Some(AloneReason::DocumentRefused { workflows: _, finding: _ }))
            )
        })
        .unwrap();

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

/// The definitions carry the context's word where they stand beside the server's own reasons: a refusal is one case for each stage, each with its own sum of reasons, and each case is titled with that word, which is the name that a client's model gives it.
///
/// Scenario: the problem's schema that the crate generates is read.
///
/// Expected behavior:
/// - the details of `deployment_refused` refer to `DeploymentRefusal`, and no definition is named `Refusal`, `Stage`, `Reason`, `DeploymentStage` or `DeploymentReason`;
/// - `DeploymentRefusal` is one of three cases, titled `DeploymentGivenRefusal`, `DeploymentAloneRefusal` and `DeploymentTogetherRefusal`, each with its stage's name and a list of at least one of its stage's reasons;
/// - each stage's reasons are one of its cases of deployments §8, in the page's order, each titled `Deployment` and its case.
#[test]
fn the_definitions_carry_the_context_s_word() {
    let schema = problem_schema();
    let defs = &schema["$defs"];
    let details = (schema["allOf"].as_array().into_iter().flatten())
        .find(|item| item["if"]["properties"]["reason"]["const"] == "deployment_refused")
        .map(|item| item["then"]["properties"]["details"].clone());
    let cases = defs[REFUSAL]["oneOf"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let stages: Vec<(Value, Value, Value, Value)> = (cases.iter())
        .map(|case| {
            let reasons = &case["properties"]["reasons"];
            (
                case["title"].clone(),
                case["properties"]["stage"]["const"].clone(),
                reasons["items"]["$ref"].clone(),
                reasons["minItems"].clone(),
            )
        })
        .collect();
    let expected: Vec<(Value, Value, Value, Value)> = (STAGES.iter().zip(REASONS))
        .map(|((title, stage), (sum, _))| {
            (
                json!(title),
                json!(stage),
                json!(format!("#/$defs/{sum}")),
                json!(1),
            )
        })
        .collect();

    assert_eq!(details, Some(json!({"$ref": "#/$defs/DeploymentRefusal"})));
    for other in [
        "Refusal",
        "Stage",
        "Reason",
        "DeploymentStage",
        "DeploymentReason",
    ] {
        assert!(defs.get(other).is_none(), "{other}");
    }
    assert_eq!(stages, expected);
    for (sum, named) in REASONS {
        let titled: Vec<(Value, Value)> = (defs[sum]["oneOf"].as_array().into_iter().flatten())
            .map(|case| {
                (
                    case["title"].clone(),
                    case["properties"]["reason"]["const"].clone(),
                )
            })
            .collect();

        assert_eq!(
            titled,
            named
                .iter()
                .map(|(title, name)| (json!(title), json!(name)))
                .collect::<Vec<_>>(),
            "{sum}"
        );
    }
}
