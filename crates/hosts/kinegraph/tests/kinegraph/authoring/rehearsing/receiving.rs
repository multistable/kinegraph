// SPDX-License-Identifier: Apache-2.0
//! What `check` and `test` say through the built program of a document that holds a receive: checked with the region that the receive opens, and rehearsed with no message, with one and with two (kinds §5, foundations §2.5, scenario §3).

use serde_json::{Value, json};

use crate::ran::ran;
use crate::shared::folder;

/// A document that holds a receive: a start, then `sent`, a transform; and `asked`, a receive of a customer's message, then `told`, a transform of what the message says.
const ASKING: &str = r#"{"kinegraph":1,"name":"d","nodes":[{"id":"start","kind":"on_start@1"},{"id":"sent","kind":"transform@1","with":{"value":{"$expr":"input"}}},{"id":"asked","kind":"receive@1","with":{"name":"question","data_schema":{"type":"object","properties":{"text":{"type":"string"}},"required":["text"]},"cap":20}},{"id":"told","kind":"transform@1","with":{"value":{"$expr":"steps.asked.output.text"}}}],"edges":[{"from":"start","to":"sent"},{"from":"asked","to":"told"}]}"#;

/// The lock file of `shop.reply@1`, an effect whose `to` is an expression that gives one of two questions, so that its firing fails where it is given any other text.
const REPLIES: &str = r#"{"lock":1,"kinds":[{"manifest":1,"kind":"shop.reply","version":"1","shape":"effect","description":"Reply to a customer.","config":{"type":"object","properties":{"to":{"type":"string","enum":["Where is it?","And the other?"],"x-takes":"expression"}},"required":["to"],"additionalProperties":false},"ports":{"main":{"schema":{"type":"object"}}}}]}"#;

/// A document of a trigger, a wait of a day, a receive of a customer's questions, and, after the receive, the effect `reply`, which is given what the question says.
const REPLYING: &str = r#"{"kinegraph":1,"name":"d","nodes":[{"id":"start","kind":"on_start@1"},{"id":"open","kind":"wait@1","with":{"duration_seconds":86400}},{"id":"asked","kind":"receive@1","with":{"name":"question","data_schema":{"type":"object","properties":{"text":{"type":"string"}},"required":["text"]},"cap":20}},{"id":"reply","kind":"shop.reply@1","with":{"to":{"$expr":"steps.asked.output.text"}}}],"edges":[{"from":"start","to":"open"},{"from":"asked","to":"reply"}]}"#;

/// A document that holds a receive is checked, with the region that the receive opens (kinds §5, foundations §2.5).
///
/// Scenario: from a folder that holds a document of a start and the transform `sent` after it, and of the receive `asked` and the transform `told` after it, `check` is run; and run again once an edge from the start enters `asked`, `told` joins `asked` and `sent` by `all_success`, and the output reads `told`.
///
/// Expected behavior:
/// - the first passes, and exits 0;
/// - the second is `document_refused`, with the finding `in_edge_not_taken` at the `to` of the edge into `asked` and `read_not_allowed` at `/output`, and none at the join of `told`; and it exits 6.
#[test]
fn a_document_of_a_receive_is_checked_with_the_region_that_it_opens() {
    let at = folder("authoring-receive-checked");
    std::fs::write(at.join("d.workflow.json"), ASKING).unwrap();
    let (passed, exit) = ran(&["check", "d.workflow.json"], &at, &[]);
    assert_eq!(
        (&passed["error"], exit),
        (&json!(null), Some(0)),
        "{passed}"
    );

    let mut document: Value = serde_json::from_str(ASKING).unwrap();
    document["edges"] = json!([
        {"from": "start", "to": "sent"},
        {"from": "asked", "to": "told"},
        {"from": "sent", "to": "told"},
        {"from": "start", "to": "asked"}
    ]);
    document["nodes"][3]["join"] = json!("all_success");
    document["output"] = json!({"$expr": "steps.told.output"});
    std::fs::write(at.join("d.workflow.json"), document.to_string()).unwrap();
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
    let (entered, not_taken) = (json!("/edges/3/to"), json!("in_edge_not_taken"));
    let (read, not_allowed) = (json!("/output"), json!("read_not_allowed"));
    assert_eq!(found, [(&entered, &not_taken), (&read, &not_allowed)]);
}

/// A project whose receive leads to an effect is checked, and its scenarios rehearsed through the program: the effect runs once for each message, and is given what that message holds (scenario §3, §5, foundations §2.1).
///
/// Scenario: a folder holds the lock file of `shop.reply@1`, whose `to` takes one of two questions alone; a document of a trigger, a wait of a day, a receive and, after it, a `shop.reply@1` that is given the question; and three scenarios: one that sends nothing and expects the run to complete; one that sends the first question after a minute, and expects it and then its reply; and one that sends the two a minute apart, and expects each and then its reply. `check` and `test` are run; and `test` again, once a fourth scenario sends the first question and then one that `to` does not take, and expects each and then its reply.
///
/// Expected behavior:
/// - `check` passes the one document, and `test` answers that three scenarios passed, and each exits 0;
/// - with the fourth, `test` is refused as `not_passed`, of 3 passed and 1 not, whose scenario stopped as `ended` with two differences: the run failed where it was expected to complete, and no token was found where the second question's reply is expected, since `reply` is given the second message's text there and not the first's; and it exits 1.
#[test]
fn an_effect_after_a_receive_is_rehearsed_once_for_each_message() {
    let at = folder("authoring-receive-rehearsed");
    std::fs::write(at.join("kinds.lock.json"), REPLIES).unwrap();
    std::fs::write(at.join("d.workflow.json"), REPLYING).unwrap();
    let scenario = |name: &str, questions: &[&str]| {
        let sent = (1_u32..).zip(questions);
        let arrivals: Vec<Value> = (sent)
            .map(|(minute, text)| {
                json!({
                    "after_seconds": 60 * minute,
                    "message": {"receive": "question", "payload": {"text": text}}
                })
            })
            .collect();
        let tokens: Vec<Value> = (questions.iter())
            .flat_map(|text| {
                [
                    json!({"node": "asked", "holds": {"/text": text}}),
                    json!({"node": "reply"}),
                ]
            })
            .collect();
        let scenario = json!({
            "scenario": 1,
            "name": name,
            "document": "d.workflow.json",
            "stand_ins": {"reply": {"output": {"sent": true}}},
            "arrivals": arrivals,
            "expect": {"status": "completed", "tokens": tokens}
        });
        let file = at.join(format!("{name}.scenario.json"));
        std::fs::write(file, scenario.to_string()).unwrap();
    };
    scenario("none", &[]);
    scenario("one", &["Where is it?"]);
    scenario("two", &["Where is it?", "And the other?"]);

    let (checked, exit) = ran(&["check"], &at, &[]);
    assert_eq!(
        (&checked["result"], exit),
        (&json!({"documents": 1}), Some(0)),
        "{checked}"
    );
    let (passed, exit) = ran(&["test"], &at, &[]);
    assert_eq!(
        (&passed["ok"], &passed["result"], exit),
        (&json!(true), &json!({"passed": 3}), Some(0)),
        "{passed}"
    );

    scenario("other", &["Where is it?", "Why?"]);
    let (refused, exit) = ran(&["test"], &at, &[]);
    let file = std::fs::canonicalize(at.join("other.scenario.json")).unwrap();
    assert_eq!(
        (
            &refused["error"]["reason"],
            &refused["error"]["details"],
            exit
        ),
        (
            &json!("not_passed"),
            &json!({"passed": 3, "not_passed": 1, "scenarios": [{
                "stopped": "ended",
                "file": file.to_str().unwrap(),
                "scenario": "other",
                "differences": [
                    {"at": "/expect/status", "expected": "completed", "found": "failed"},
                    {"at": "/expect/tokens/3", "expected": {"node": "reply"}}
                ]
            }]}),
            Some(1)
        ),
        "{refused}"
    );
}
