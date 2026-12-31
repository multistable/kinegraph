// SPDX-License-Identifier: Apache-2.0
//! What `describe` gives of each leaf of an author in a folder: `init`, `convert`, `check` and `test`, `dev`, and the leaves of `kinds`; and what the one sentence of `test` and of `dev` says that an author waits on.

use serde_json::{Value, json};

/// What `describe` gives of `init`, of `convert`, and of each leaf of an author in a folder that judges, `check` and `test`: its path, how it lasts and what it gives, its examples and its reasons, in their order.
pub(super) fn authoring() -> [(&'static str, Value, Value, Vec<&'static str>); 4] {
    [
        (
            "init",
            json!({"effect": "write", "server": false, "stays": false, "timeout_seconds": 60, "result": "results.v1.json#/$defs/WrittenProject"}),
            json!(["kinegraph init refunds", "kinegraph init refunds --rust"]),
            vec![
                "unknown_option",
                "invalid_variable",
                "invalid_argument",
                "path_taken",
                "write_refused",
            ],
        ),
        (
            "convert",
            json!({"effect": "write", "server": false, "stays": false, "timeout_seconds": 60, "result": "results.v1.json#/$defs/Converted"}),
            json!([
                "kinegraph convert refunds.json",
                "kinegraph convert refunds.json --kind agent_task=refunds.greet@1",
                "kinegraph convert late.json --document refunds/refunds.workflow.json"
            ]),
            vec![
                "unknown_option",
                "invalid_variable",
                "invalid_argument",
                "no_file",
                "read_refused",
                "file_unreadable",
                "not_converted",
                "document_refused",
                "path_taken",
                "write_refused",
            ],
        ),
        (
            "check",
            json!({"effect": "read", "server": false, "stays": false, "timeout_seconds": 60, "result": "results.v1.json#/$defs/Checked"}),
            json!([
                "kinegraph check",
                "kinegraph check refunds",
                "kinegraph check refunds/refunds.workflow.json"
            ]),
            vec![
                "unknown_option",
                "invalid_variable",
                "invalid_argument",
                "no_file",
                "read_refused",
                "file_unreadable",
                "document_refused",
            ],
        ),
        (
            "test",
            json!({"effect": "read", "server": false, "stays": false, "timeout_seconds": 60, "result": "results.v1.json#/$defs/Tested"}),
            json!([
                "kinegraph test",
                "kinegraph test refunds",
                "kinegraph test refunds/refunds.scenario.json"
            ]),
            vec![
                "unknown_option",
                "invalid_variable",
                "invalid_argument",
                "no_file",
                "read_refused",
                "file_unreadable",
                "scenario_refused",
                "not_passed",
            ],
        ),
    ]
}

/// What `describe` gives of `dev`, as `authoring` gives it of the leaves that judge: it writes, stays, states `untrusted` and every event, and meets the reasons of its words, its settings, its folder and project file, its store and address, of `kinds lock`, `check` and its calls, and of its runner, then those that its server answers.
pub(super) fn developing() -> (&'static str, Value, Value, Vec<&'static str>) {
    (
        "dev",
        json!({"effect": "write", "server": false, "stays": true, "untrusted": true, "events": ["ready", "heartbeat", "checked", "deployed", "reloaded", "refused", "worker", "said", "end"]}),
        json!(["kinegraph dev", "kinegraph dev refunds"]),
        vec![
            "unknown_option",
            "invalid_variable",
            "invalid_argument",
            "settings_refused",
            "no_file",
            "read_refused",
            "file_unreadable",
            "project_refused",
            "store_refused",
            "store_unreachable",
            "listen_refused",
            "manifests_not_given",
            "write_refused",
            "document_refused",
            "server_unreachable",
            "reply_unread",
            "runner_refused",
            "too_large",
            "malformed",
            "unavailable",
            "internal_error",
            "deployment_refused",
        ],
    )
}

/// What `describe` gives of each leaf of `kinds`, `kinds lock`, `kinds list` and `kinds show`, as `authoring` gives it of the leaves that judge.
pub(super) fn kinds() -> [(&'static str, Value, Value, Vec<&'static str>); 3] {
    [
        (
            "kinds lock",
            json!({"effect": "write", "server": false, "stays": false, "timeout_seconds": 600, "result": "results.v1.json#/$defs/LockedKinds"}),
            json!([
                "kinegraph kinds lock",
                "kinegraph kinds lock refunds",
                "kinegraph kinds lock refunds --check"
            ]),
            vec![
                "unknown_option",
                "invalid_variable",
                "invalid_argument",
                "no_file",
                "read_refused",
                "file_unreadable",
                "project_refused",
                "manifests_not_given",
                "leaf_timed_out",
                "lock_stale",
                "write_refused",
            ],
        ),
        (
            "kinds list",
            json!({"effect": "read", "server": false, "stays": false, "timeout_seconds": 60, "result": "results.v1.json#/$defs/ListedKinds"}),
            json!([
                "kinegraph kinds list",
                "kinegraph kinds list refunds --limit 10",
                "kinegraph kinds list refunds --after refunds.greet@1"
            ]),
            vec![
                "unknown_option",
                "invalid_variable",
                "invalid_argument",
                "no_file",
                "read_refused",
                "file_unreadable",
                "document_refused",
            ],
        ),
        (
            "kinds show",
            json!({"effect": "read", "server": false, "stays": false, "timeout_seconds": 60, "result": "results.v1.json#/$defs/ShownKind"}),
            json!([
                "kinegraph kinds show refunds.greet@1",
                "kinegraph kinds show refunds.greet@1 refunds",
                "kinegraph kinds show refunds.greet@1 refunds --out manifest.json"
            ]),
            vec![
                "unknown_option",
                "invalid_variable",
                "invalid_argument",
                "no_file",
                "read_refused",
                "file_unreadable",
                "document_refused",
                "no_kind",
                "write_refused",
            ],
        ),
    ]
}

/// The descriptions of `test` and `dev` each say, in their one sentence, what an author waits on: a rehearsal runs no worker's code, and answers an effect or a process given no stand-in with its kind's first example (scenario §2); `dev` writes `ready` once the folder is deployed and its workers' programs are started (project §5).
///
/// Scenario: `describe test` and `describe dev` are run.
///
/// Expected behavior:
/// - `test`'s description is its one sentence, which says that it runs no worker's code and what an effect or a process given no stand-in gets;
/// - `dev`'s is its one sentence, which says when it writes `ready`;
/// - each is no longer than 200 characters.
#[test]
fn the_descriptions_of_test_and_dev_say_what_an_author_waits_on() {
    let described = ["test", "dev"].map(|path| {
        let (line, _) = super::line(&["describe", path]);
        line["result"]["leaf"]["description"]
            .as_str()
            .unwrap()
            .to_owned()
    });

    assert_eq!(
        described,
        [
            "Rehearse each scenario that it is given, where it is, against the document that it names, and run no worker's code: an effect or a process given no stand-in gets its kind's first example.",
            "Serve a project on this machine, write `ready` once the folder is deployed and its workers' programs are started, and bring the server to what the folder states when a file of it changes.",
        ]
    );
    for description in &described {
        assert!(description.chars().count() <= 200, "{description}");
    }
}
