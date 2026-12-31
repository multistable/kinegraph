// SPDX-License-Identifier: Apache-2.0
//! What `check` and `test` say through the built program of a document that holds the work of a mounted process, checked by its kind's manifest and rehearsed from its stand-in; what `test` says where no reason names what it meets, a scenario that holds what this build does not carry out, in one line of the log, at `error`, whose text holds a file's name or a document's key as it is, whatever it holds (command line §1, §4, security §4); what both say of a project whose effect takes a template (document §4); and one line, within its nesting, of a scenario that does not pass whose expectation nests deep (command line §1, §10).

use std::process::Command;

use serde_json::{Value, json};

use super::ran::ran;
use crate::lines::line;
use crate::logged::logged;
use crate::shared::folder;

/// A document whose run completes: a start, then a wait of a minute.
const PLAIN: &str = r#"{"kinegraph":1,"name":"d","nodes":[{"id":"start","kind":"on_start@1"},{"id":"pause","kind":"wait@1","with":{"duration_seconds":60}}],"edges":[{"from":"start","to":"pause"}]}"#;

/// A document that holds a node of a mounted process: a start, then `pack`, of `shop.pack@1`, then, on its port `packed`, the transform `sent`, whose `value` is what `pack` emitted.
const PACKING: &str = r#"{"kinegraph":1,"name":"d","nodes":[{"id":"start","kind":"on_start@1"},{"id":"pack","kind":"shop.pack@1"},{"id":"sent","kind":"transform@1","with":{"value":{"$expr":"steps.pack.output"}}}],"edges":[{"from":"start","to":"pack"},{"from":"pack","port":"packed","to":"sent"}]}"#;

/// The lock file of `shop.pack@1`, a mounted process that closes on `packed` and states the failure `shop.no_box`.
const PACKS: &str = r#"{"lock":1,"kinds":[{"manifest":1,"kind":"shop.pack","version":"1","shape":"process","description":"Pack an order.","config":{"type":"object","additionalProperties":false},"ports":{"packed":{"closes":true,"schema":{"type":"object"}}},"failures":{"shop.no_box":{"description":"No box holds the order."}},"runner":"temporal","timeout_seconds":60}]}"#;

/// A document that holds a node of a mounted process is checked by its kind's manifest in the lock file beside it.
///
/// Scenario: from a folder that holds the lock file of `shop.pack@1`, a mounted process, and a document of a node of that kind and a transform of what it emits on `packed`, `check` is run; and run again once the node states a `retry`, which such a node takes none of.
///
/// Expected behavior:
/// - the first passes, and exits 0;
/// - the second is `document_refused` with the finding `field_not_taken` at the node's `retry`, and exits 6.
#[test]
fn a_document_of_a_mounted_process_is_checked_by_its_manifest() {
    let at = folder("authoring-mounted-checked");
    std::fs::write(at.join("kinds.lock.json"), PACKS).unwrap();
    std::fs::write(at.join("d.workflow.json"), PACKING).unwrap();
    let (passed, exit) = ran(&["check", "d.workflow.json"], &at, &[]);
    assert_eq!(
        (&passed["error"], exit),
        (&json!(null), Some(0)),
        "{passed}"
    );

    let retried = PACKING.replace(
        r#""kind":"shop.pack@1""#,
        r#""kind":"shop.pack@1","retry":{"attempts":2}"#,
    );
    std::fs::write(at.join("d.workflow.json"), retried).unwrap();
    let (refused, exit) = ran(&["check", "d.workflow.json"], &at, &[]);
    let error = &refused["error"];
    assert_eq!(
        (&error["reason"], exit),
        (&json!("document_refused"), Some(6))
    );
    let findings = error["details"]["findings"].as_array().unwrap();
    let found: Vec<_> = (findings.iter())
        .map(|it| (&it["at"], &it["rule"]))
        .collect();
    let (place, rule) = (json!("/nodes/1/retry"), json!("field_not_taken"));
    assert_eq!(found, [(&place, &rule)]);
}

/// Returns the text of [`PACKING`] with the transform `told` after `pack`'s port `failed`, whose `value` is what `pack` emitted there.
fn told() -> String {
    let mut told: Value = serde_json::from_str(PACKING).unwrap();
    let node = json!({
        "id": "told",
        "kind": "transform@1",
        "with": {"value": {"$expr": "steps.pack.output"}}
    });
    let edge = json!({"from": "pack", "port": "failed", "to": "told"});
    for (list, more) in [("nodes", node), ("edges", edge)] {
        told[list].as_array_mut().unwrap().push(more);
    }
    told.to_string()
}

/// The work of a mounted process is rehearsed from its stand-in through the program: the run goes on by the port that closed the node, and a run that waits for nothing that the scenario gives passes where its scenario expects it `running`, and else is told its difference (scenario §2, §6, command line §5).
///
/// Scenario: a folder holds the lock file of `shop.pack@1`, a mounted process, and two documents of a start, a node `pack` of that kind and the transform `sent` on `packed`, the second with the transform `told` on `failed` too; and four scenarios, whose stand-in for `pack` closes it on `packed` after a day, expecting `sent` to hold what was emitted; on `failed`, by the second document, expecting `told` to hold the error; on `failed`, by the first, expecting the run to fail; and closes nothing, expecting the run to be `running`. `check` is run of each document, then `test` of the folder; and `test` again, once a fifth scenario, whose stand-in closes nothing either, expects the run to complete.
///
/// Expected behavior:
/// - `check` passes each document, and `test` answers that four scenarios passed, and each exits 0;
/// - with the fifth, `test` is refused as `not_passed`, of 4 passed and 1 not, whose one scenario is the fifth's, stopped as `waiting`, with the difference of `/expect/status`, `completed` expected and `running` found, and exits 1.
#[test]
fn the_work_of_a_mounted_process_is_rehearsed_from_its_stand_in() {
    let at = folder("authoring-mounted-rehearsed");
    std::fs::write(at.join("kinds.lock.json"), PACKS).unwrap();
    std::fs::write(at.join("d.workflow.json"), PACKING).unwrap();
    std::fs::write(at.join("told.workflow.json"), told()).unwrap();
    let scenario = |name: &str, document: &str, emits: &Value, expect: &Value| {
        let scenario = json!({
            "scenario": 1,
            "name": name,
            "document": document,
            "stand_ins": {"pack": {"emits": emits}},
            "expect": expect
        });
        let file = at.join(format!("{name}.scenario.json"));
        std::fs::write(file, scenario.to_string()).unwrap();
    };
    let no_box =
        json!([{"port": "failed", "payload": {"type": "shop.no_box", "message": "No box."}}]);
    scenario(
        "a-day",
        "d.workflow.json",
        &json!([{"port": "packed", "payload": {"boxes": 2}, "after_seconds": 86_400}]),
        &json!({"status": "completed", "tokens": [{"node": "sent", "holds": {"/value/boxes": 2}}]}),
    );
    scenario(
        "failed-answered",
        "told.workflow.json",
        &no_box,
        &json!({"status": "completed", "tokens": [{"node": "told", "holds": {"/value/type": "shop.no_box"}}]}),
    );
    scenario(
        "failed",
        "d.workflow.json",
        &no_box,
        &json!({"status": "failed"}),
    );
    scenario(
        "open",
        "d.workflow.json",
        &json!([]),
        &json!({"status": "running"}),
    );

    for document in ["d.workflow.json", "told.workflow.json"] {
        let (checked, exit) = ran(&["check", document], &at, &[]);
        assert_eq!((&checked["ok"], exit), (&json!(true), Some(0)), "{checked}");
    }
    let (passed, exit) = ran(&["test"], &at, &[]);
    assert_eq!(
        (&passed["ok"], &passed["result"], exit),
        (&json!(true), &json!({"passed": 4}), Some(0)),
        "{passed}"
    );

    scenario(
        "open-too",
        "d.workflow.json",
        &json!([]),
        &json!({"status": "completed"}),
    );
    let (refused, exit) = ran(&["test"], &at, &[]);
    let file = std::fs::canonicalize(at.join("open-too.scenario.json")).unwrap();
    assert_eq!(
        (
            &refused["error"]["reason"],
            &refused["error"]["details"],
            exit
        ),
        (
            &json!("not_passed"),
            &json!({"passed": 4, "not_passed": 1, "scenarios": [{
                "stopped": "waiting",
                "file": file.to_str().unwrap(),
                "scenario": "open-too",
                "differences": [{"at": "/expect/status", "expected": "completed", "found": "running"}]
            }]}),
            Some(1)
        ),
        "{refused}"
    );
}

/// A scenario that holds what this build does not carry out is said in one line of the log at `error`, whose text names the scenario's file, as the system resolves it, and the arrival by its pointer, with nothing on standard output, and the program exits 1.
///
/// Scenario: from a folder that holds a document whose run completes, and a scenario of it with one arrival, a request to stop, `test` is run.
///
/// Expected behavior:
/// - standard output is empty;
/// - standard error is one line of the log, at `error`, whose text names the scenario's file, as the system resolves it, and `/arrivals/0`;
/// - it exits 1.
#[test]
fn a_scenario_that_holds_what_this_build_does_not_carry_out_is_said_on_standard_error() {
    let at = folder("authoring-not-carried-out");
    std::fs::write(at.join("d.workflow.json"), PLAIN).unwrap();
    let scenario = at.join("a.scenario.json");
    std::fs::write(
        &scenario,
        r#"{"scenario":1,"name":"a","document":"d.workflow.json","arrivals":[{"stop":{}}]}"#,
    )
    .unwrap();

    let ran = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .arg("test")
        .env_clear()
        .current_dir(&at)
        .output()
        .unwrap();

    let (out, err) = (
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr),
    );
    let file = std::fs::canonicalize(&scenario).unwrap();
    let logged = logged(err.as_bytes());
    assert_eq!(out, "");
    assert_eq!(logged.len(), 1, "{err}");
    assert_eq!(logged[0].0, "error");
    assert!(logged[0].1.contains(&*file.to_string_lossy()), "{err}");
    assert!(logged[0].1.contains("`/arrivals/0`"), "{err}");
    assert_eq!(ran.status.code(), Some(1));
}

/// A scenario that does not pass, whose expectation would take the line deeper than anything read, is left out of `not_passed`'s scenarios, and the program answers one line.
///
/// Scenario: from a folder that holds a document whose run completes, and a scenario of it that expects of `pause` a token that holds at `/x` a list nested 248 deep, so that the entry's `expected` nests 250 deep, `test` is run.
///
/// Expected behavior:
/// - standard output is one line, and standard error is empty;
/// - the line is refused as `not_passed`, of none passed and 1 not, with no scenario;
/// - it exits 1.
#[test]
fn a_scenario_whose_expectation_nests_deep_is_one_line_of_not_passed() {
    let at = folder("authoring-nested-expectation");
    std::fs::write(at.join("d.workflow.json"), PLAIN).unwrap();
    let deep = format!("{}{}", "[".repeat(248), "]".repeat(248));
    std::fs::write(
        at.join("a.scenario.json"),
        format!(
            r#"{{"scenario":1,"name":"a","document":"d.workflow.json","expect":{{"tokens":[{{"node":"pause","holds":{{"/x":{deep}}}}}]}}}}"#
        ),
    )
    .unwrap();

    let ran = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .arg("test")
        .env_clear()
        .current_dir(&at)
        .output()
        .unwrap();

    let said = line(&ran);
    assert_eq!(
        (&said["reason"], &said["details"]),
        (
            &json!("not_passed"),
            &json!({"passed": 0, "not_passed": 1, "scenarios": []})
        )
    );
    assert_eq!(ran.status.code(), Some(1));
}

/// What the log says of a scenario that holds what this build does not carry out is one line whatever its file is named: its text holds the file's path as it is, and the line writes each control character of it as its escape.
///
/// Scenario: from a folder that holds a document whose run completes, and a scenario of it named `a`, a line feed and `b.scenario.json`, with one arrival, a request to stop, `test` is run.
///
/// Expected behavior:
/// - standard output is empty;
/// - standard error is one line of the log, whose text names the scenario's file with its line feed as it is;
/// - it exits 1.
#[test]
fn a_scenario_whose_file_s_name_holds_a_line_feed_is_said_on_one_line() {
    let at = folder("authoring-line-feed-in-a-name");
    std::fs::write(at.join("d.workflow.json"), PLAIN).unwrap();
    std::fs::write(
        at.join("a\nb.scenario.json"),
        r#"{"scenario":1,"name":"a","document":"d.workflow.json","arrivals":[{"stop":{}}]}"#,
    )
    .unwrap();

    let ran = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .arg("test")
        .env_clear()
        .current_dir(&at)
        .output()
        .unwrap();

    let (out, err) = (
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr),
    );
    let logged = logged(err.as_bytes());
    assert_eq!(out, "");
    assert_eq!(logged.len(), 1, "{err}");
    assert!(logged[0].1.contains("a\nb.scenario.json"), "{err}");
    assert_eq!(ran.status.code(), Some(1));
}

/// What the log says of a document's place that this build does not carry out is one line whatever a key of the document holds: its text holds the place as it is, and the line writes each control character of it as its escape.
///
/// Scenario: from a folder that holds the lock file of `shop.refund@1`, whose configuration takes `headers`, an object that may be an expression at any position, a document whose refund reads a secret under the key of `headers` that is `x`, a line feed and `y`, and a scenario of it, `test` is run.
///
/// Expected behavior:
/// - standard output is empty;
/// - standard error is one line of the log, whose text names the place of that read with its line feed as it is;
/// - it exits 1.
#[test]
fn a_place_whose_key_holds_a_line_feed_is_said_on_one_line() {
    let at = folder("authoring-line-feed-in-a-key");
    std::fs::write(
        at.join("kinds.lock.json"),
        r#"{"lock":1,"kinds":[{"manifest":1,"kind":"shop.refund","version":"1","shape":"effect","description":"Refund an order.","config":{"type":"object","properties":{"order_id":{"type":"string"},"headers":{"type":"object","x-takes":"expression"}},"required":["order_id"],"additionalProperties":false},"ports":{"main":{"schema":{"type":"object"}}}}]}"#,
    )
    .unwrap();
    std::fs::write(
        at.join("d.workflow.json"),
        r#"{"kinegraph":1,"name":"d","nodes":[{"id":"start","kind":"on_start@1"},{"id":"refund","kind":"shop.refund@1","with":{"order_id":"o1","headers":{"x\ny":{"$expr":"secrets.k"}}}}],"edges":[{"from":"start","to":"refund"}]}"#,
    )
    .unwrap();
    std::fs::write(
        at.join("a.scenario.json"),
        r#"{"scenario":1,"name":"a","document":"d.workflow.json"}"#,
    )
    .unwrap();

    let ran = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .arg("test")
        .env_clear()
        .current_dir(&at)
        .output()
        .unwrap();

    let (out, err) = (
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr),
    );
    let logged = logged(err.as_bytes());
    assert_eq!(out, "", "{err}");
    assert_eq!(logged.len(), 1, "{err}");
    assert!(logged[0].1.contains("/nodes/1/with/headers/x\ny"), "{err}");
    assert_eq!(ran.status.code(), Some(1));
}

/// The lock file of `shop.tell@1`, an effect whose `note` takes a template and holds the one text that [`TELLING`] prints of Ann's two parcels, so that a run of any other text fails there.
const TELLS: &str = r#"{"lock":1,"kinds":[{"manifest":1,"kind":"shop.tell","version":"1","shape":"effect","description":"Tell a customer.","config":{"type":"object","properties":{"note":{"type":"string","enum":["Dear Ann, 2 parcels wait: [{\"at\":\"desk\",\"id\":\"p1\"}]."],"x-takes":"template"}},"required":["note"],"additionalProperties":false},"ports":{"main":{"schema":{"type":"object"}}}}]}"#;

/// A document whose effect `tell`, of `shop.tell@1`, is given a template of four slots, the last of which finds nothing.
const TELLING: &str = r#"{"kinegraph":1,"name":"d","nodes":[{"id":"start","kind":"on_start@1"},{"id":"tell","kind":"shop.tell@1","with":{"note":"Dear {{ input.name }}, {{ input.count }} parcels wait: {{ input.parcels }}{{ input.gone }}."}}],"edges":[{"from":"start","to":"tell"}]}"#;

/// A project whose effect takes a template is checked, and its scenario rehearsed, with each slot's value printed in the text that the effect is given.
///
/// Scenario: a folder holds the lock file of `shop.tell@1`, whose `note` takes a template and holds one text alone, a document that writes `note` as a template, and a scenario of it whose event holds a name, a count written `2.0` and a list of a parcel, and which expects `tell` to emit what its stand-in gives. `check` and `test` are run; then `test`, once the event holds another name; and `check`, once a slot holds an expression.
///
/// Expected behavior:
/// - `check` passes, and so does the scenario: `tell` was given the one text that its `note` holds;
/// - with the other name the scenario does not pass, for two differences: the run failed, and no token was found where `tell`'s is expected;
/// - the slot of an expression is `document_refused` with one finding at `note`, `wrong_form`, whose message names the slot.
#[test]
fn a_project_whose_effect_takes_a_template_is_checked_and_rehearsed() {
    let at = folder("authoring-template");
    std::fs::write(at.join("kinds.lock.json"), TELLS).unwrap();
    std::fs::write(at.join("d.workflow.json"), TELLING).unwrap();
    let scenario = |name: &str| {
        let text = json!({
            "scenario": 1,
            "name": "a",
            "document": "d.workflow.json",
            "event": {"name": name, "count": 2.0, "parcels": [{"id": "p1", "at": "desk"}]},
            "stand_ins": {"tell": {"output": {"told": true}}},
            "expect": {"status": "completed", "tokens": [{"node": "tell", "holds": {"/told": true}}]}
        });
        std::fs::write(at.join("a.scenario.json"), text.to_string()).unwrap();
    };
    scenario("Ann");
    let (checked, exit) = ran(&["check"], &at, &[]);
    assert_eq!(
        (&checked["result"], exit),
        (&json!({"documents": 1}), Some(0))
    );
    let (passed, exit) = ran(&["test"], &at, &[]);
    assert_eq!((&passed["result"], exit), (&json!({"passed": 1}), Some(0)));

    scenario("Bob");
    let (other, exit) = ran(&["test"], &at, &[]);
    assert_eq!(
        (&other["error"]["reason"], exit),
        (&json!("not_passed"), Some(1))
    );
    assert_eq!(
        other["error"]["details"]["scenarios"][0]["differences"],
        json!([
            {"at": "/expect/status", "expected": "completed", "found": "failed"},
            {"at": "/expect/tokens/0", "expected": {"node": "tell", "holds": {"/told": true}}}
        ])
    );

    let faulty = TELLING.replace("input.count", "input.count + 1");
    std::fs::write(at.join("d.workflow.json"), faulty).unwrap();
    let (refused, exit) = ran(&["check"], &at, &[]);
    let error = &refused["error"];
    assert_eq!(
        (&error["reason"], exit),
        (&json!("document_refused"), Some(6))
    );
    let findings = error["details"]["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{refused}");
    assert_eq!(
        (&findings[0]["at"], &findings[0]["rule"]),
        (&json!("/nodes/1/with/note"), &json!("wrong_form"))
    );
    let message = findings[0]["message"].as_str().unwrap();
    assert!(message.contains("\"input.count + 1\""), "{message}");
}
