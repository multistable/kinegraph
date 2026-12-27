// SPDX-License-Identifier: Apache-2.0
//! The leaves of releases run as their caller runs them against a server that the built program runs: a folder planned, deployed and read back, each by the next action of the one before; a plan that holds a refusal, which is the line that `deploy` of the same answers; and plans and deployments past the bound of a line, cut, and written whole by `--out`.

use std::path::Path;

use serde_json::{Value, json};

use super::{RESULTS, commands, ran};
use crate::running::{DEVELOPMENT, Running};

/// A document of the workflow `name` that names no kind beyond kinegraph's own: a start, then a wait of a minute.
fn plain(name: &str) -> String {
    format!(
        r#"{{"kinegraph":1,"name":"{name}","nodes":[{{"id":"start","kind":"on_start@1"}},{{"id":"pause","kind":"wait@1","with":{{"duration_seconds":60}}}}],"edges":[{{"from":"start","to":"pause"}}]}}"#
    )
}

/// Writes into `folder` one [`plain`] document of each of `names`.
fn documents(folder: &Path, names: impl IntoIterator<Item = String>) {
    std::fs::create_dir_all(folder).unwrap();
    for name in names {
        std::fs::write(folder.join(format!("{name}.workflow.json")), plain(&name)).unwrap();
    }
}

/// Returns whether `value` passes the result's schema that `results.v1.json` names `name`.
fn passes(name: &str, value: &Value) -> bool {
    let mut schema: Value = serde_json::from_str(RESULTS).unwrap();
    schema["$ref"] = json!(format!("#/$defs/{name}"));
    schema.as_object_mut().unwrap().remove("anyOf");
    jsonschema::validator_for(&schema).unwrap().is_valid(value)
}

/// Returns the words of `command`, a next action's, after the program's name.
fn words(command: &str) -> Vec<&str> {
    command.split(' ').skip(1).collect()
}

/// A folder is planned, then deployed by the plan's next action, then read back by the deployment's, and deployed again it changes nothing.
///
/// Scenario: a server holds no workflow; a folder `refunds` holds a document of `a` and a scenario of it that passes; `releases plan refunds` is run, then its next action as it is written, then that one's next action; then the deployment is run again.
///
/// Expected behavior:
/// - the plan exits 0 with one change, `added`, of `a`, and its next action is `kinegraph releases deploy <the folder as the system resolves it>`, of the same server and space;
/// - the deployment exits 0, numbered 1, with the plan's changes, and its next action is `kinegraph releases deployment 1`, of the same server and space;
/// - the read exits 0, untrusted, with the deployment numbered 1, its changes, and its evidence `{passed: 1}`;
/// - each result passes the schema that its leaf names;
/// - deployed again, the deployment is numbered 2, with no change.
#[test]
fn a_folder_is_planned_deployed_and_read_back_by_the_next_actions() {
    let at = crate::shared::folder("releasing-a-folder");
    let (_running, address) = Running::ready_in(&at, &DEVELOPMENT);
    let server = format!("http://{address}");
    let asked = format!(" --server {server} --space shop");
    documents(&at.join("refunds"), ["a".to_owned()]);
    let scenario = json!({"scenario": 1, "name": "a", "document": "a.workflow.json", "expect": {"status": "completed"}});
    std::fs::write(at.join("refunds/a.scenario.json"), scenario.to_string()).unwrap();

    let (plan, plan_exit) = ran(
        &at,
        &[
            "releases", "plan", "refunds", "--server", &server, "--space", "shop",
        ],
        &[],
    );
    let deploy_command = commands(&plan)[0].clone();
    let (deployed, deployed_exit) = ran(&at, &words(&deploy_command), &[]);
    let read_command = commands(&deployed)[0].clone();
    let (read, read_exit) = ran(&at, &words(&read_command), &[]);
    let (again, _) = ran(&at, &words(&deploy_command), &[]);

    let folder = std::fs::canonicalize(at.join("refunds")).unwrap();
    let changes = &plan["result"]["changes"];
    assert_eq!(
        (plan_exit, &changes[0]["change"], &changes[0]["workflow"]),
        (Some(0), &json!("added"), &json!("a")),
        "{plan}"
    );
    assert_eq!(changes.as_array().map(Vec::len), Some(1));
    assert_eq!(
        deploy_command,
        format!("kinegraph releases deploy {}{asked}", folder.display())
    );
    assert_eq!(
        (deployed_exit, &deployed["result"]),
        (Some(0), &json!({"number": 1, "changes": changes})),
        "{deployed}"
    );
    assert_eq!(
        read_command,
        format!("kinegraph releases deployment 1{asked}")
    );
    let deployment = &read["result"];
    assert_eq!(
        (
            read_exit,
            &read["untrusted"],
            &deployment["number"],
            &deployment["changes"],
            &deployment["evidence"]
        ),
        (
            Some(0),
            &json!(true),
            &json!(1),
            changes,
            &json!({"passed": 1})
        ),
        "{read}"
    );
    for (name, result) in [
        ("PlanResult", &plan),
        ("DeployResult", &deployed),
        ("DeploymentResult", &read),
    ] {
        assert!(passes(name, &result["result"]), "{name}: {result}");
    }
    assert_eq!(
        again["result"],
        json!({"number": 2, "changes": []}),
        "{again}"
    );
}

/// A plan that holds a refusal is the line that `deploy` of the same answers, but for its command.
///
/// Scenario: a server holds no workflow; `releases plan --revision a@sha256:` and sixty-four zeros is run, then `releases deploy` with the same words.
///
/// Expected behavior:
/// - each is refused as `deployment_refused`, at the stage `given`, `digest_unknown` of `a`, and the two exit alike;
/// - the two lines are equal but for `command` and the next action that describes each leaf.
#[test]
fn a_plan_that_holds_a_refusal_is_the_line_of_deploy() {
    let at = crate::shared::folder("releasing-a-refusal");
    let (_running, address) = Running::ready_in(&at, &DEVELOPMENT);
    let server = format!("http://{address}");
    let revision = format!("a@sha256:{}", "0".repeat(64));
    let asked = |path: &str| {
        let words = [
            "releases",
            path,
            "--revision",
            revision.as_str(),
            "--server",
            server.as_str(),
            "--space",
            "shop",
        ];
        ran(&at, &words, &[])
    };

    let (mut plan, plan_exit) = asked("plan");
    let (mut deploy, deploy_exit) = asked("deploy");

    assert_eq!(
        (
            &plan["error"]["reason"],
            &plan["error"]["details"]["stage"],
            &plan["error"]["details"]["reasons"][0]["reason"]
        ),
        (
            &json!("deployment_refused"),
            &json!("given"),
            &json!("digest_unknown")
        ),
        "{plan}"
    );
    assert_eq!(plan_exit, deploy_exit);
    for (line, path) in [
        (&mut plan, "releases plan"),
        (&mut deploy, "releases deploy"),
    ] {
        line["command"] = Value::Null;
        let described = (line["next_actions"].as_array_mut().unwrap().iter_mut())
            .find(|action| action["command"] == json!(format!("kinegraph describe {path}")))
            .unwrap();
        *described = Value::Null;
    }
    assert_eq!(plan, deploy);
}

/// A plan and a deployment past the bound of a line are cut to how many of their changes are of each `change`, a deployment's with its number, and `--out` writes each whole.
///
/// Scenario: a server holds no workflow; a folder `first` holds sixty documents, each of a workflow with a long name, and a folder `second` sixty others; `releases plan first` is run, then with `--out plan.json`; `releases deploy first`; `releases deploy second --prune --out deployed.json`; then `releases deployment 2`, and with `--out deployment.json`.
///
/// Expected behavior:
/// - the plan is cut, `result_cut`, to `{counts: {added: 60}}`, and `plan.json` holds the plan whole, which passes `PlanResult`;
/// - the first deployment is cut to `{number: 1, counts: {added: 60}}`, and `deployed.json` holds the second whole, numbered 2, which passes `DeployResult`;
/// - the read is cut to `{number: 2, counts: {added: 60, retired: 60}}`, and `deployment.json` holds the deployment whole, which passes `DeploymentResult`;
/// - each cut passes the schema that its leaf names.
#[test]
fn plans_and_deployments_past_the_bound_are_cut_and_written_whole() {
    let at = crate::shared::folder("releasing-past-the-bound");
    let (_running, address) = Running::ready_in(&at, &DEVELOPMENT);
    let server = format!("http://{address}");
    let named = |part: &'static str| {
        (0..60).map(move |at| format!("refund-of-an-order-{part}-{at:03}-by-the-desk-of-the-shop"))
    };
    documents(&at.join("first"), named("first"));
    documents(&at.join("second"), named("second"));
    let asked = |words: &[&str]| {
        ran(
            &at,
            &[words, &["--server", server.as_str(), "--space", "shop"]].concat(),
            &[],
        )
        .0
    };

    let plan = asked(&["releases", "plan", "first"]);
    let plan_out = asked(&["releases", "plan", "first", "--out", "plan.json"]);
    let first = asked(&["releases", "deploy", "first"]);
    let second = asked(&[
        "releases",
        "deploy",
        "second",
        "--prune",
        "--out",
        "deployed.json",
    ]);
    let read = asked(&["releases", "deployment", "2"]);
    let read_out = asked(&["releases", "deployment", "2", "--out", "deployment.json"]);

    let whole = |file: &str| -> Value {
        serde_json::from_slice(&std::fs::read(at.join(file)).unwrap()).unwrap()
    };
    for (line, cut, name) in [
        (&plan, json!({"counts": {"added": 60}}), "PlanResult"),
        (
            &first,
            json!({"number": 1, "counts": {"added": 60}}),
            "DeployResult",
        ),
        (
            &read,
            json!({"number": 2, "counts": {"added": 60, "retired": 60}}),
            "DeploymentResult",
        ),
    ] {
        assert_eq!(
            (&line["result_cut"], &line["result"]),
            (&json!(true), &cut),
            "{line}"
        );
        assert!(passes(name, &line["result"]), "{name}");
    }
    for (line, file, name, number) in [
        (&plan_out, "plan.json", "PlanResult", Value::Null),
        (&second, "deployed.json", "DeployResult", json!(2)),
        (&read_out, "deployment.json", "DeploymentResult", json!(2)),
    ] {
        let whole = whole(file);
        assert_eq!(line["ok"], json!(true), "{line}");
        assert!(passes(name, &whole), "{name}: {whole}");
        assert_eq!(whole.get("number").cloned().unwrap_or(Value::Null), number);
    }
    assert_eq!(
        whole("plan.json")["changes"].as_array().map(Vec::len),
        Some(60)
    );
    assert_eq!(
        whole("deployment.json")["changes"].as_array().map(Vec::len),
        Some(120)
    );
}
