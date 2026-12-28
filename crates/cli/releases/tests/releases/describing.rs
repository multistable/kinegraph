// SPDX-License-Identifier: Apache-2.0
//! What each leaf of releases states of itself (command line §7, §8, §11): what it does to the space and the permission that it needs, whether its result is untrusted, its time and its result's schema, its examples, and the reasons that it may be refused for beside those of every leaf that asks a server.

use kinegraph_cli_releases::Leaf;
use serde_json::{Value, json};

/// The program's own reasons of a folder, its check and its rehearsals, in the order in which `releases plan` and `releases deploy` meet them.
const FOLDER: [&str; 6] = [
    "no_file",
    "read_refused",
    "file_unreadable",
    "document_refused",
    "scenario_refused",
    "not_passed",
];

/// Returns the names of the reasons that `leaf`, a description as `describe` writes it, may be refused for, in their order.
fn reasons(leaf: &Value) -> Vec<String> {
    (leaf["errors"].as_array().unwrap().iter())
        .map(|error| error["reason"].as_str().unwrap().to_owned())
        .collect()
}

/// Each leaf of releases states its effect, its permission, its trust, its time, its result and its reasons, and each of its examples asks the server in development about the space `dev`, which `dev` deploys to.
///
/// Scenario: the description of each of `releases plan`, `releases deploy` and `releases deployment` is written as `describe` writes it.
///
/// Expected behavior:
/// - `releases plan` reads, needs `plan`, states no trust of its own, so its result is trusted, finishes within 180 seconds and states `results.v1.json#/$defs/PlanResult`; `releases deploy` writes, needs `deploy`, and the same but `DeployResult`; `releases deployment` reads, needs `read`, is untrusted, finishes within 90 and states `DeploymentResult`;
/// - the reasons of `releases plan` and `releases deploy` end with `no_file`, `read_refused`, `file_unreadable`, `document_refused`, `scenario_refused`, `not_passed`, `write_refused`, then the server's, `deployment_refused` among them; those of `releases deployment` hold none of the six of the folder and no `deployment_refused`;
/// - every example ends with `--server http://127.0.0.1:5463 --space dev`.
#[test]
fn each_leaf_states_what_it_does_and_needs() {
    let described =
        Leaf::ALL.map(|leaf| serde_json::to_value(leaf.description().unwrap()).unwrap());

    let stated = |leaf: &Value| {
        json!([
            leaf["effect"],
            leaf["permissions"],
            leaf["untrusted"],
            leaf["timeout_seconds"],
            leaf["result"]
        ])
    };
    let [plan, deploy, deployment] = &described;
    assert_eq!(
        [stated(plan), stated(deploy), stated(deployment)],
        [
            json!([
                "read",
                ["plan"],
                null,
                180,
                "results.v1.json#/$defs/PlanResult"
            ]),
            json!([
                "write",
                ["deploy"],
                null,
                180,
                "results.v1.json#/$defs/DeployResult"
            ]),
            json!([
                "read",
                ["read"],
                true,
                90,
                "results.v1.json#/$defs/DeploymentResult"
            ]),
        ]
    );
    let folder = FOLDER;
    for composing in [plan, deploy] {
        let reasons = reasons(composing);
        let at = reasons
            .iter()
            .position(|reason| reason == "no_file")
            .unwrap();
        assert_eq!(
            reasons[at..at + 7],
            [&folder[..], &["write_refused"]].concat()
        );
        assert!(
            reasons[at + 7..].contains(&"deployment_refused".to_owned()),
            "{reasons:?}"
        );
    }
    let read = reasons(deployment);
    assert!(
        !read
            .iter()
            .any(|reason| folder.contains(&reason.as_str()) || reason == "deployment_refused"),
        "{read:?}"
    );
    for leaf in &described {
        for example in leaf["examples"].as_array().unwrap() {
            let example = example.as_str().unwrap();
            assert!(
                example.ends_with(" --server http://127.0.0.1:5463 --space dev"),
                "{example}"
            );
        }
    }
}
