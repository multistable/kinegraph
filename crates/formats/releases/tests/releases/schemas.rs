// SPDX-License-Identifier: Apache-2.0
//! What the schemas of the calls' bodies take, and the cases of a change: what holds whether or not the generator of `contracts/` takes `null` out of a member that may be left out.

use kinegraph_releases::{
    Deploy, DeployReply, Deployment, DeploymentBody, PlanReply, RevisionBody, WorkflowsBody,
};
use schemars::JsonSchema;
use serde_json::{Value, json};

/// Returns the schema of `T`, as JSON.
fn schema<T: JsonSchema>() -> Value {
    serde_json::to_value(schemars::schema_for!(T)).unwrap_or(Value::Null)
}

/// Returns the definition that `reference`, a `$ref` of the form `#/$defs/<name>`, names in `root`, or null where it names none.
fn defined<'v>(root: &'v Value, reference: &Value) -> &'v Value {
    reference
        .as_str()
        .and_then(|text| text.strip_prefix("#/$defs/"))
        .and_then(|name| root.get("$defs")?.get(name))
        .unwrap_or(&Value::Null)
}

/// Returns the names of the properties that `object`'s schema states, in their order.
fn properties(object: &Value) -> Vec<&str> {
    object
        .get("properties")
        .and_then(Value::as_object)
        .map_or_else(Vec::new, |properties| {
            properties.keys().map(String::as_str).collect()
        })
}

/// A body of each call takes the members that its call takes, and no other.
///
/// Scenario: the schemas of the bodies of `deploy`, which `plan` takes too, `deployment`, `workflows` and `revision` are generated.
///
/// Expected behavior:
/// - each refuses a member that it does not state;
/// - `deploy` states `workflows`, which it needs, and `manifests`, `prune`, a boolean, `labels`, which names `Labels`, and `evidence`, an object;
/// - `deployment` states `number`, which it needs, an integer from 1 held in 32 bits, which the published file states as 1 to 4,294,967,295;
/// - `workflows` states `limit` and `after`, and needs neither;
/// - `revision` states `workflow` and `revision`, and needs both.
#[test]
fn a_body_takes_its_calls_members_and_no_other() {
    let deploy = schema::<Deploy>();
    let deployment_body = schema::<DeploymentBody>();
    let workflows_body = schema::<WorkflowsBody>();
    let revision_body = schema::<RevisionBody>();

    for body in [&deploy, &deployment_body, &workflows_body, &revision_body] {
        assert_eq!(body["additionalProperties"], json!(false));
    }
    assert_eq!(
        properties(&deploy),
        ["workflows", "manifests", "prune", "labels", "evidence"]
    );
    assert_eq!(deploy["required"], json!(["workflows"]));
    let stated = |member: &str| deploy["properties"][member].to_string();
    assert!(
        stated("prune").contains("\"boolean\""),
        "{}",
        stated("prune")
    );
    assert!(
        stated("labels").contains("#/$defs/Labels"),
        "{}",
        stated("labels")
    );
    assert!(
        stated("evidence").contains("\"object\""),
        "{}",
        stated("evidence")
    );
    assert_eq!(properties(&deployment_body), ["number"]);
    assert_eq!(deployment_body["required"], json!(["number"]));
    let number = &deployment_body["properties"]["number"];
    assert_eq!(
        (&number["type"], &number["minimum"], &number["format"]),
        (&json!("integer"), &json!(1), &json!("uint32"))
    );
    assert_eq!(properties(&workflows_body), ["limit", "after"]);
    assert_eq!(workflows_body.get("required"), None);
    assert_eq!(properties(&revision_body), ["workflow", "revision"]);
    assert_eq!(revision_body["required"], json!(["workflow", "revision"]));
}

/// A workflow is stated in one of two ways, each closed, and a revision stated by its name is a text of any form.
///
/// Scenario: the schema of an item of `deploy`'s `workflows` is read from the body's schema.
///
/// Expected behavior:
/// - it is either of two objects, each refusing a member that it does not state;
/// - the first states and needs `document`, an object of any members;
/// - the second states and needs `name`, a workflow's name of 63 characters at most, and `revision`, a text with no pattern and no length, so that one written as no digest is reaches the deployment's first stage.
#[test]
fn a_workflow_is_stated_in_one_of_two_closed_ways() {
    let deploy = schema::<Deploy>();
    let stated = defined(&deploy, &deploy["properties"]["workflows"]["items"]["$ref"]);
    let ways = stated["anyOf"].as_array().cloned().unwrap_or_default();

    assert_eq!(ways.len(), 2);
    for way in &ways {
        assert_eq!(way["additionalProperties"], json!(false));
    }
    assert_eq!(properties(&ways[0]), ["document"]);
    assert_eq!(ways[0]["required"], json!(["document"]));
    assert_eq!(ways[0]["properties"]["document"]["type"], json!("object"));
    assert_eq!(properties(&ways[1]), ["name", "revision"]);
    assert_eq!(ways[1]["required"], json!(["name", "revision"]));
    let name = defined(&deploy, &ways[1]["properties"]["name"]["$ref"]);
    assert_eq!(
        (&name["pattern"], &name["maxLength"]),
        (&json!("^[a-z0-9]+(-[a-z0-9]+)*$"), &json!(63))
    );
    let revision = &ways[1]["properties"]["revision"];
    assert_eq!(revision["type"], json!("string"));
    assert_eq!(
        (
            revision.get("pattern"),
            revision.get("minLength"),
            revision.get("maxLength")
        ),
        (None, None, None)
    );
}

/// A change is one of three cases, told apart by `change`: only a change that leaves a live revision names it, and only a change of a live revision says what differs, always in its three lists.
///
/// Scenario: the schema of a change is read from the schema of what `deploy` answers.
///
/// Expected behavior:
/// - it is one of three objects, whose `change` is `added`, `retired` or `changed`, and no fourth;
/// - `added` needs `change`, `workflow` and `revision`; `retired` needs `change` and `workflow`, and states neither `revision` nor `differs`; `changed` needs `differs` beside the three of `added`, which `added` does not state;
/// - `differs` needs its three lists, `nodes`, `fields` and `kinds`, empty or not.
#[test]
fn a_change_is_added_retired_or_changed() {
    let reply = schema::<DeployReply>();
    let change = defined(&reply, &reply["properties"]["changes"]["items"]["$ref"]);
    let cases = change["oneOf"].as_array().cloned().unwrap_or_default();

    let named: Vec<&Value> = cases
        .iter()
        .map(|case| &case["properties"]["change"]["const"])
        .collect();
    assert_eq!(
        named,
        [&json!("added"), &json!("retired"), &json!("changed")]
    );
    assert_eq!(
        cases[0]["required"],
        json!(["change", "workflow", "revision"])
    );
    assert_eq!(cases[0]["properties"].get("differs"), None);
    assert_eq!(cases[1]["required"], json!(["change", "workflow"]));
    assert_eq!(
        (
            cases[1]["properties"].get("revision"),
            cases[1]["properties"].get("differs")
        ),
        (None, None)
    );
    assert_eq!(
        cases[2]["required"],
        json!(["change", "workflow", "revision", "differs"])
    );
    let differs = defined(&reply, &cases[2]["properties"]["differs"]["$ref"]);
    assert_eq!(differs["required"], json!(["nodes", "fields", "kinds"]));
}

/// A deployment read back needs every member that it always holds, and leaves `labels` and `evidence` to be there where it has them (API §7.2).
///
/// Scenario: the schema of what `deployment` answers is generated.
///
/// Expected behavior:
/// - it needs `number`, `made_by`, `made_at`, `prune` and `changes`, and states `labels` and `evidence` without needing them;
/// - `made_at` names the definition `Instant`.
#[test]
fn a_deployment_needs_what_it_always_holds() {
    let deployment = schema::<Deployment>();

    assert_eq!(
        deployment["required"],
        json!(["number", "made_by", "made_at", "prune", "changes"])
    );
    assert_eq!(
        properties(&deployment),
        [
            "number", "made_by", "made_at", "prune", "labels", "evidence", "changes"
        ]
    );
    assert_eq!(
        deployment["properties"]["made_at"]["$ref"],
        json!("#/$defs/Instant")
    );
}

/// A plan's reply is one of two objects, each needing its one member and refusing the other.
///
/// Scenario: the schema of what `plan` answers is generated.
///
/// Expected behavior:
/// - it is either of two objects, each refusing a member that it does not state;
/// - the first needs `changes` alone, and the second `refusal` alone.
#[test]
fn a_plan_answers_changes_or_a_refusal() {
    let reply = schema::<PlanReply>();
    let cases = reply["anyOf"].as_array().cloned().unwrap_or_default();

    assert_eq!(cases.len(), 2);
    for case in &cases {
        assert_eq!(case["additionalProperties"], json!(false));
    }
    assert_eq!(
        (&cases[0]["required"], &cases[1]["required"]),
        (&json!(["changes"]), &json!(["refusal"]))
    );
}

/// A deployment's number is from 1, as the deployments of a space are numbered (deployments §7).
///
/// Scenario: the schema of what `deploy` answers is generated.
///
/// Expected behavior:
/// - `number` is an integer of at least 1, and is needed beside `changes`.
#[test]
fn a_deployment_is_numbered_from_1() {
    let reply = schema::<DeployReply>();
    let number = &reply["properties"]["number"];

    assert_eq!(
        (&number["type"], &number["minimum"]),
        (&json!("integer"), &json!(1))
    );
    assert_eq!(reply["required"], json!(["number", "changes"]));
}

/// `workflows` takes a `limit` from 1 to 100, as every list does.
///
/// Scenario: the schema of `workflows`' body is generated.
///
/// Expected behavior:
/// - `limit` is an integer of at least 1 and at most 100.
#[test]
fn workflows_takes_a_limit_from_1_to_100() {
    let limit = &schema::<WorkflowsBody>()["properties"]["limit"];

    assert_eq!(
        (&limit["minimum"], &limit["maximum"]),
        (&json!(1), &json!(100))
    );
}
