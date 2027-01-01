// SPDX-License-Identifier: Apache-2.0
//! Every file of a protocol reads past what a later build adds: no object in it refuses a member, whether another case holds it or none does, but in the definitions that it leaves: a call's body, which the server reads and refuses a member more of, a sum whose cases are told apart by what each refuses, and a case of another sum that refuses what tells it apart (API §1, §9; scenario §6; command line §3; versions §2). The results of the program's own leaves state the reply of `read` as the call's file states it.

use kinegraph_output::{ProgramRefusal, Reason, ScenarioRefused};
use serde_json::{Value, json};

use crate::line::readers::refusal;
use crate::problems::written as problem;
use crate::record_values;
use crate::schemas::{CALLS, complaints_at, complaints_of_at, referred_name, schema_at, with};
use crate::values::written;

/// The files of a protocol beside the calls of [`CALLS`]: `doctor`'s result, a leaf's description, the line, a problem, a record's parts, what a rehearsal gives and the results of the program's own leaves, none of which holds a call's body; each with the definitions that it leaves, those of the leaf's file and the listing of the results' file, whose refusals tell their cases apart.
const PROTOCOLS: [(&str, &[&str]); 7] = [
    ("contracts/schemas/doctor.v1.json", &[]),
    (
        "contracts/schemas/leaf.v1.json",
        &["Described", "Sense", "ProgramReasonItem"],
    ),
    ("contracts/schemas/line.v1.json", &[]),
    ("contracts/schemas/problem.v1.json", &[]),
    ("contracts/schemas/record.v1.json", &[]),
    ("contracts/schemas/rehearsal.v1.json", &[]),
    ("contracts/schemas/results.v1.json", &["Listing"]),
];

/// Returns the pointer of each member, from `at` down, that `schema` states refused: a member of `properties` stated `false`, and `additionalProperties` or `unevaluatedProperties` stated `false` by an object whose keys no pattern states.
fn refused(schema: &Value, at: &str) -> Vec<String> {
    match schema {
        Value::Object(object) => {
            let mut found = Vec::new();
            if let Some(Value::Object(members)) = object.get("properties") {
                let stated = members.iter().filter(|(_, member)| **member == false);
                found.extend(stated.map(|(name, _)| format!("{at}/properties/{name}")));
            }
            for keyword in ["additionalProperties", "unevaluatedProperties"] {
                let keyed = object.contains_key("patternProperties");
                if !keyed && object.get(keyword) == Some(&Value::Bool(false)) {
                    found.push(format!("{at}/{keyword}"));
                }
            }
            for (key, value) in object {
                found.extend(refused(value, &format!("{at}/{key}")));
            }
            found
        }
        Value::Array(items) => (items.iter().enumerate())
            .flat_map(|(index, item)| refused(item, &format!("{at}/{index}")))
            .collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => Vec::new(),
    }
}

/// No file of a protocol states a member as refused outside the definitions that it leaves: a reader of each reads past a member that it does not know, of another case or of none.
///
/// Scenario: each committed file of a protocol is walked, outside the definitions that it leaves; then a schema whose case states `kind` as `false`, and one that states `additionalProperties: false`, are walked.
///
/// Expected behavior:
/// - no file states a member as refused outside the definitions that it leaves;
/// - each planted schema is found where it refuses.
#[test]
fn no_file_of_a_protocol_states_a_member_as_refused() {
    for &(path, leaves) in PROTOCOLS.iter().chain(&CALLS) {
        let mut schema = schema_at(path).unwrap();
        if let Some(Value::Object(definitions)) = schema.get_mut("$defs") {
            definitions.retain(|name, _| !leaves.contains(&name.as_str()));
        }
        assert_eq!(refused(&schema, ""), Vec::<String>::new(), "{path}");
    }
    let stated = json!({"oneOf": [{"properties": {"kind": false}}]});
    let closed = json!({"properties": {"at": {}}, "additionalProperties": false});
    assert_eq!(refused(&stated, ""), ["/oneOf/0/properties/kind"]);
    assert_eq!(refused(&closed, ""), ["/additionalProperties"]);
}

/// A case of the line, of a problem, of a record's parts and of what a rehearsal gives takes a key that another case states: a later build may add that key to the case (API §9, scenario §6, command line §3). The members of a later build in `doctor`'s result and in a leaf's description are held by `the_checks_pass_their_schema` and by `each_leaf_description_passes_the_leaf_schema`.
///
/// Scenario: a line of `scenario_refused` with a scenario, by its file, refused as `document_unreadable`, with its `at` and with `findings`, which only `document_refused` states, is judged by the line's schema; the same refusal by the definition `ScenarioRefusal` of the rehearsal's schema; a `deployment_refused` problem whose `name_twice` reason holds `kind`, which only `manifest_unasked` and `manifest_refused` state, by the problem's schema; and a running run with an `ended_at`, which only a run that ended states, by the definition `Run` of the record's schema.
///
/// Expected behavior:
/// - each passes.
#[test]
fn a_case_takes_a_key_that_another_case_states() {
    let unreadable = json!({"reasons": [{
        "reason": "document_unreadable",
        "at": "/document",
        "findings": [],
    }]});
    let scenario_refused = refusal(&ProgramRefusal::ScenarioRefused(ScenarioRefused {
        count: 1,
        scenarios: Vec::new(),
    }));
    let line = with(
        &scenario_refused,
        "/error/details",
        "scenarios",
        Some(
            json!([{"file": "/srv/flows/refunds.scenario.json", "reasons": unreadable["reasons"]}]),
        ),
    );
    let deployment = problem(Reason::DeploymentRefused).unwrap();
    let named = Some(json!("shop.refund@1"));
    let deployment = with(&deployment, "/details/reasons/0", "kind", named);
    let running = written(&record_values::running_run());
    let at = Some(json!("2026-12-22T09:31:00Z"));

    assert_eq!(complaints_at(PROTOCOLS[2].0, &line), Ok(Vec::new()));
    assert_eq!(complaints_at(PROTOCOLS[3].0, &deployment), Ok(Vec::new()));
    assert_eq!(
        complaints_of_at(PROTOCOLS[4].0, "Run", &with(&running, "", "ended_at", at)),
        Ok(Vec::new())
    );
    assert_eq!(
        complaints_of_at(PROTOCOLS[5].0, "ScenarioRefusal", &unreadable),
        Ok(Vec::new())
    );
}

/// Returns the names of the definitions of `schema` that the definition `name` reaches, itself among them, in the order of their names; none where `schema` has no definition of that name.
fn reached(schema: &Value, name: &str) -> Vec<String> {
    let mut found = std::collections::BTreeSet::new();
    let mut next = vec![name.to_owned()];
    while let Some(name) = next.pop() {
        let Some(definition) = schema.pointer(&format!("/$defs/{name}")) else {
            continue;
        };
        if !found.insert(name) {
            continue;
        }
        let mut values = vec![definition];
        while let Some(value) = values.pop() {
            if let Some(referred) = referred_name(value) {
                next.push(referred.to_owned());
            }
            match value {
                Value::Object(object) => values.extend(object.values()),
                Value::Array(items) => values.extend(items),
                Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
            }
        }
    }
    found.into_iter().collect()
}

/// The results of the program's own leaves state the reply of `read` as the call's file states it: what `runs read` gives whole is the call's reply (command line §8), so a reader of the one takes what a reader of the other takes.
///
/// Scenario: in the schema of runs' call `read` and in that of the results, the definitions that `ReadReply`, the reply of `read`, reaches are found by its name, and each is compared with the one of its name in the other file.
///
/// Expected behavior:
/// - each file holds `ReadReply`, and the two reach the same definitions, among them `Failure`, `Firing`, `Message`, `Open` and `Run`;
/// - each of them is the same in the two files.
#[test]
fn the_results_state_a_runs_record_as_the_calls_file_does() {
    let call = schema_at("contracts/schemas/read.v1.json").unwrap();
    let results = schema_at("contracts/schemas/results.v1.json").unwrap();
    let reached_by_call = reached(&call, "ReadReply");

    assert_eq!(reached(&results, "ReadReply"), reached_by_call);
    for name in ["Failure", "Firing", "Message", "Open", "ReadReply", "Run"] {
        assert!(reached_by_call.iter().any(|one| one == name), "{name}");
    }
    for name in &reached_by_call {
        let at = format!("/$defs/{name}");
        assert_eq!(results.pointer(&at), call.pointer(&at), "{name}");
    }
}
