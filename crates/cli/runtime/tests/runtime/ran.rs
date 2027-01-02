// SPDX-License-Identifier: Apache-2.0
//! What a leaf that ran says: the line of its result, the line of a refusal of its own, and the `ready` of one that stays, each written as a caller reads it (command line §1, §2, §5).

use std::collections::BTreeMap;

use graphs::{Finding, Name, Rule};
use kinegraph_cli_runtime::{print_event, ready_event, refusal_line, result_line};
use output::{
    DocumentRefused, Event, Layer, Leaf, LeafDescription, Line, Migrated, NotPassed,
    NotPassedScenario, ProgramRefusal, Readied, RefusedScenario, ScenarioRefused, ServeReady,
    SettingRefusal, SettingsRefused, StoreUnreachable, written_bytes,
};
use rehearsals::{Difference, ExpectedToken, ScenarioName, Unfit};
use serde_json::{Map, Value, json};

use crate::planted::TREE;
use crate::streams::Gone;

/// Returns the planted leaf of `path`.
fn planted(path: &str) -> &'static LeafDescription {
    TREE.leaf(path).unwrap()
}

/// Returns how deep `value` nests: 0 where it is no object and no list, and otherwise one deeper than the deepest value that it holds.
fn depth(value: &Value) -> usize {
    match value {
        Value::Array(items) => 1 + items.iter().map(depth).max().unwrap_or(0),
        Value::Object(members) => 1 + members.values().map(depth).max().unwrap_or(0),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => 0,
    }
}

/// Returns `args` as an object of arguments.
fn args(args: &Value) -> Map<String, Value> {
    args.as_object().cloned().unwrap()
}

/// A leaf's result is its line, with what it ran with, the result whole and no next action, and exits 0.
///
/// Scenario: `migrate` gives that it left the store at 1 and found it at 1, run with `config` given a path of 200 characters; then that it left it at 1, with no `found`, run with nothing.
///
/// Expected behavior:
/// - the first line is the leaf's command, `args` with the path cut to its first 128 characters and `…`, `result` with `left` and `found`, and empty next actions, byte for byte, and its exit class is 0;
/// - the second holds `args` as `{}` and `result` as `{"left":1}`.
#[test]
fn a_result_is_its_line_with_its_args_and_no_next_action() {
    let migrate = planted("migrate");
    let found = Migrated {
        left: 1,
        found: Some(1),
    };
    let made = Migrated {
        left: 1,
        found: None,
    };

    let path = "p".repeat(200);
    let line = result_line(migrate, &args(&json!({"config": path})), &found).unwrap();
    let alone = result_line(migrate, &Map::new(), &made).unwrap();

    let cut = format!("{}…", "p".repeat(128));
    assert_eq!(
        line.text().unwrap(),
        format!(
            "{{\"format_version\":1,\"ok\":true,\"command\":\"kinegraph migrate\",\"args\":{{\"config\":\"{cut}\"}},\"result\":{{\"left\":1,\"found\":1}},\"next_actions\":[]}}\n"
        )
    );
    assert_eq!(line.exit_class(), 0);
    let alone: Value = serde_json::from_str(&alone.text().unwrap()).unwrap();
    assert_eq!(
        (&alone["args"], &alone["result"]),
        (&json!({}), &json!({"left": 1}))
    );
}

/// A leaf's refusal of its own is its line, with what it ran with, its reason's code, message, details and fix, followed by the leaf's description and the program's, and exits with its code's class.
///
/// Scenario: `migrate`, run with `config` given a path of 200 characters, is refused as a store that does not answer.
///
/// Expected behavior:
/// - the line is `ok` false, of `kinegraph migrate`, with `args` holding the path cut to its first 128 characters and `…`;
/// - its error is `transient`, `store_unreachable`, answered by the caller, as its row of command line §5 gives, with what the system said in its details, and the fix to give the same invocation again;
/// - its next actions are `kinegraph describe migrate`, then `kinegraph describe`;
/// - its exit class is 7.
#[test]
fn a_refusal_of_the_leaf_s_own_is_followed_by_its_description_and_the_program_s() {
    let path = "p".repeat(200);
    let refusal = ProgramRefusal::StoreUnreachable(StoreUnreachable {
        why: "disk I/O error".to_owned(),
        sqlstate: None,
    });

    let line = refusal_line(
        planted("migrate"),
        &args(&json!({"config": path})),
        &refusal,
    )
    .unwrap();

    let said: Value = serde_json::from_str(&line.text().unwrap()).unwrap();
    let cut = format!("{}…", "p".repeat(128));
    let commands: Vec<&Value> = (said["next_actions"].as_array().unwrap().iter())
        .map(|action| &action["command"])
        .collect();
    assert_eq!(
        (&said["ok"], &said["command"], &said["args"]),
        (
            &json!(false),
            &json!("kinegraph migrate"),
            &json!({"config": cut})
        )
    );
    assert_eq!(
        (
            &said["error"]["code"],
            &said["error"]["reason"],
            &said["error"]["answers"],
            &said["error"]["details"],
        ),
        (
            &json!("transient"),
            &json!("store_unreachable"),
            &json!("caller"),
            &json!({"why": "disk I/O error"}),
        )
    );
    assert_eq!(
        said["fix"],
        "Give the same invocation again once the store that the settings name answers."
    );
    assert_eq!(
        commands,
        [
            &json!("kinegraph describe migrate"),
            &json!("kinegraph describe")
        ]
    );
    assert_eq!(line.exit_class(), 7);
}

/// A refusal of the settings that is past a refusal's bound holds the first of its settings that fit, in their order, and the count of them all; a refusal within it holds every one.
///
/// Scenario: `serve` is refused as `settings_refused` with 40 settings, each with a change of 200 characters, run with `config`; then with the first 3 of them alone.
///
/// Expected behavior:
/// - the first line is no longer than 4,096 bytes, its line feed among them, and one more setting would make it longer;
/// - its `count` is 40, and its `settings` are the first of the 40, in their order;
/// - its exit class is 6, `invalid_input`;
/// - the second holds its 3 settings, and the count 3.
#[test]
fn a_refusal_of_the_settings_holds_as_many_as_fit_and_the_count_of_all() {
    let settings: Vec<SettingRefusal> = (1..=40)
        .map(|at| SettingRefusal::new(&format!("key{at}"), Layer::File, "c".repeat(200)))
        .collect();
    let refused = |settings: &[SettingRefusal]| {
        let refusal = ProgramRefusal::SettingsRefused(SettingsRefused {
            count: u32::try_from(settings.len()).unwrap(),
            settings: settings.to_vec(),
        });
        let given = args(&json!({"config": "settings.toml"}));
        refusal_line(planted("serve"), &given, &refusal).unwrap()
    };
    let details = |line: &Line| {
        let said: Value = serde_json::from_str(&line.text().unwrap()).unwrap();
        said["error"]["details"].clone()
    };

    let (all, few) = (refused(&settings), refused(&settings[..3]));

    let (text, held) = (all.text().unwrap(), details(&all));
    let kept = held["settings"].as_array().unwrap();
    let next = serde_json::to_string(&settings[kept.len()]).unwrap();
    assert!(text.len() <= 4096, "{}", text.len());
    assert!(text.len() + 1 + next.len() > 4096, "{}", text.len());
    assert_eq!(held["count"], 40);
    assert_eq!(
        Value::from(kept.clone()),
        serde_json::to_value(&settings[..kept.len()]).unwrap()
    );
    assert_eq!(all.exit_class(), 6);
    assert_eq!(
        details(&few),
        json!({"count": 3, "settings": serde_json::to_value(&settings[..3]).unwrap()})
    );
}

/// A refusal of a document that is past a refusal's bound holds the first of its findings that fit, in their order, and the count of them all.
///
/// Scenario: `check` is refused as `document_refused` with 40 findings, each with a message of 200 characters, run with `document`; then with the first 3 of them alone.
///
/// Expected behavior:
/// - the first line is no longer than 4,096 bytes, and one more finding would make it longer;
/// - its `count` is 40, and its `findings` are the first of the 40, in their order;
/// - the second holds its 3 findings, and the count 3.
#[test]
fn a_refusal_of_a_document_holds_as_many_findings_as_fit_and_the_count_of_all() {
    let findings: Vec<Finding> = (0..40)
        .map(|at| Finding {
            at: format!("/nodes/{at}").parse().unwrap(),
            location: None,
            rule: Rule::FieldNotTaken,
            message: "m".repeat(200),
        })
        .collect();
    let refused = |findings: &[Finding]| {
        let refusal = ProgramRefusal::DocumentRefused(DocumentRefused {
            count: u32::try_from(findings.len()).unwrap(),
            findings: findings.to_vec(),
        });
        let given = args(&json!({"document": "refunds.workflow.json"}));
        refusal_line(planted("check"), &given, &refusal).unwrap()
    };
    let details = |line: &Line| {
        let said: Value = serde_json::from_str(&line.text().unwrap()).unwrap();
        said["error"]["details"].clone()
    };

    let (all, few) = (refused(&findings), refused(&findings[..3]));

    let (text, held) = (all.text().unwrap(), details(&all));
    let kept = held["findings"].as_array().unwrap();
    let next = serde_json::to_string(&findings[kept.len()]).unwrap();
    assert!(text.len() <= 4096, "{}", text.len());
    assert!(text.len() + 1 + next.len() > 4096, "{}", text.len());
    assert_eq!(held["count"], 40);
    assert_eq!(
        Value::from(kept.clone()),
        serde_json::to_value(&findings[..kept.len()]).unwrap()
    );
    assert_eq!(
        details(&few),
        json!({"count": 3, "findings": serde_json::to_value(&findings[..3]).unwrap()})
    );
}

/// A refusal of scenarios that is past a refusal's bound holds the first of its scenarios that fit, in their order, and its counts of them all: of those that do not fit, and of those that did not pass and passed.
///
/// Scenario: the planted `check` is refused as `scenario_refused` with 40 scenarios, each by a file of 200 characters and refused as `document_unreadable`; then as `not_passed`, of 2 that passed and 40 that did not, each by such a file and ended with no difference, each run with `path`.
///
/// Expected behavior:
/// - each line is no longer than 4,096 bytes, and one more scenario would make it longer;
/// - `scenario_refused`'s `count` is 40, and `not_passed`'s counts are 2 and 40;
/// - each holds the first of its scenarios, in their order.
#[test]
fn a_refusal_of_scenarios_holds_as_many_as_fit_and_the_counts_of_all() {
    let file = |at: usize| format!("/{at:03}{}", "s".repeat(196));
    let refused: Vec<RefusedScenario> = (0..40)
        .map(|at| RefusedScenario {
            file: file(at),
            scenario: Some(ScenarioName(format!("s{at}"))),
            reasons: vec![Unfit::DocumentUnreadable {
                at: "/document".parse().unwrap(),
            }],
        })
        .collect();
    let not_passed: Vec<NotPassedScenario> = (0..40)
        .map(|at| NotPassedScenario::Ended {
            file: file(at),
            scenario: ScenarioName(format!("s{at}")),
            differences: Vec::new(),
        })
        .collect();
    let given = args(&json!({"path": ["refunds"]}));
    let lines = [
        ProgramRefusal::ScenarioRefused(ScenarioRefused {
            count: 40,
            scenarios: refused.clone(),
        }),
        ProgramRefusal::NotPassed(NotPassed {
            passed: 2,
            not_passed: 40,
            scenarios: not_passed.clone(),
        }),
    ]
    .map(|refusal| refusal_line(planted("check"), &given, &refusal).unwrap());
    let written = [
        serde_json::to_value(&refused).unwrap(),
        serde_json::to_value(&not_passed).unwrap(),
    ];

    for (line, all) in lines.iter().zip(&written) {
        let text = line.text().unwrap();
        let said: Value = serde_json::from_str(&text).unwrap();
        let kept = said["error"]["details"]["scenarios"].as_array().unwrap();
        let next = serde_json::to_string(&all[kept.len()]).unwrap();
        assert!(text.len() <= 4096, "{}", text.len());
        assert!(text.len() + 1 + next.len() > 4096, "{}", text.len());
        assert_eq!(&all.as_array().unwrap()[..kept.len()], &kept[..]);
    }
    let details = |line: &Line| {
        let said: Value = serde_json::from_str(&line.text().unwrap()).unwrap();
        said["error"]["details"].clone()
    };
    assert_eq!(details(&lines[0])["count"], 40);
    assert_eq!(
        (
            details(&lines[1])["passed"].clone(),
            details(&lines[1])["not_passed"].clone()
        ),
        (json!(2), json!(40))
    );
}

/// A scenario of `not_passed` that would take the line deeper than anything read is as one that does not fit: the list stops before it, and the counts still say all.
///
/// Scenario: the planted `check`, run with `path`, is refused as `not_passed`, of 1 that passed and 2 that did not: the first ended with no difference, and the second with a difference of an entry of `tokens` whose `expected` nests 250 deep, which the line would hold 257 deep, and which takes far fewer bytes than the line's bound.
///
/// Expected behavior:
/// - the line is written, no longer than 4,096 bytes and nesting no deeper than 256;
/// - its `scenarios` hold the first scenario alone;
/// - its counts are 1 passed and 2 not.
#[test]
fn a_scenario_that_would_nest_the_line_too_deep_is_left_out_of_not_passed() {
    let mut deep = Value::Null;
    for _ in 0..248 {
        deep = Value::Array(vec![deep]);
    }
    let expected = ExpectedToken {
        node: Name("pause".to_owned()),
        port: None,
        holds: Some(BTreeMap::from([("/x".parse().unwrap(), deep)])),
    };
    let shallow = NotPassedScenario::Ended {
        file: "/s/a.scenario.json".to_owned(),
        scenario: ScenarioName("a".to_owned()),
        differences: Vec::new(),
    };
    let nested = NotPassedScenario::Ended {
        file: "/s/b.scenario.json".to_owned(),
        scenario: ScenarioName("b".to_owned()),
        differences: vec![Difference::token(0, expected, None)],
    };
    let refusal = ProgramRefusal::NotPassed(NotPassed {
        passed: 1,
        not_passed: 2,
        scenarios: vec![shallow.clone(), nested.clone()],
    });
    assert_eq!(depth(&serde_json::to_value(&nested).unwrap()), 253);

    let line = refusal_line(planted("check"), &args(&json!({"path": ["s"]})), &refusal).unwrap();

    let text = line.text().unwrap();
    let said: Value = serde_json::from_str(&text).unwrap();
    assert!(text.len() <= 4096, "{}", text.len());
    assert!(depth(&said) <= 256, "{}", depth(&said));
    assert_eq!(
        said["error"]["details"],
        json!({"passed": 1, "not_passed": 2, "scenarios": [serde_json::to_value(&shallow).unwrap()]})
    );
}

/// A list fitted to its line's last byte is held whole, and one byte more leaves its last item out.
///
/// Scenario: `serve` is refused as `settings_refused` with a count of 2, run with `config`; its two settings are made so that they and the comma between them take exactly what the line without them leaves to 4,096 bytes; then the second's change is one character longer.
///
/// Expected behavior:
/// - the first line is 4,096 bytes, its line feed among them, and holds both settings and the count 2;
/// - the second holds the first setting alone, and the count 2.
#[test]
fn a_list_fitted_to_its_line_s_last_byte_is_held_whole() {
    let line = |settings: Vec<SettingRefusal>| {
        let refusal = ProgramRefusal::SettingsRefused(SettingsRefused { count: 2, settings });
        let given = args(&json!({"config": "settings.toml"}));
        let line = refusal_line(planted("serve"), &given, &refusal).unwrap();
        line.text().unwrap()
    };
    let details = |text: &str| {
        let said: Value = serde_json::from_str(text).unwrap();
        said["error"]["details"].clone()
    };
    let first = SettingRefusal::new("key1", Layer::File, "c".repeat(200));
    let second = |change: usize| SettingRefusal::new("key2", Layer::File, "c".repeat(change));
    let room = 4096 - line(Vec::new()).len();
    let left = room - written_bytes(&first).unwrap() - 1 - written_bytes(&second(0)).unwrap();
    let (exact, over) = (
        vec![first.clone(), second(left)],
        vec![first, second(left + 1)],
    );

    let (fitted, past) = (line(exact.clone()), line(over.clone()));

    assert_eq!(fitted.len(), 4096);
    assert_eq!(
        details(&fitted),
        json!({"count": 2, "settings": serde_json::to_value(&exact).unwrap()})
    );
    assert_eq!(
        details(&past),
        json!({"count": 2, "settings": serde_json::to_value(&over[..1]).unwrap()})
    );
}

/// A leaf that stays opens with its `ready`, of the line's command, written as one line, which holds `untrusted` where the leaf's description states it.
///
/// Scenario: `serve`'s `ready` with its address is written on a stream that takes it, and on one that refuses every write; then the `ready` of the same leaf whose description states `untrusted` is made.
///
/// Expected behavior:
/// - the stream holds `ready`, the line's version, `kinegraph serve` and the address as `url`, byte for byte, with its one line feed;
/// - on the stream that refuses, what the system said is given back, and nothing is a fault;
/// - the `ready` of the leaf that states `untrusted` holds it, before `url`.
#[test]
fn a_leaf_that_stays_opens_with_its_ready_of_the_line_s_command() {
    let ready = ready_event(
        planted("serve"),
        Readied::Serve(ServeReady {
            url: "http://127.0.0.1:5463".to_owned(),
        }),
    );
    let mut out = Vec::new();

    let written = print_event(&ready, &mut out).unwrap();
    let refused = print_event(&ready, &mut Gone).unwrap();

    assert!(written.is_ok());
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "{\"event\":\"ready\",\"format_version\":1,\"command\":\"kinegraph serve\",\"url\":\"http://127.0.0.1:5463\"}\n"
    );
    assert!(matches!(ready, Event::Ready(_)));
    assert_eq!(refused.unwrap_err().kind(), std::io::ErrorKind::BrokenPipe);
    let stated = LeafDescription::new(Leaf {
        untrusted: true,
        ..planted("serve").leaf().clone()
    })
    .unwrap();
    let held = ready_event(
        &stated,
        Readied::Serve(ServeReady {
            url: "http://127.0.0.1:5463".to_owned(),
        }),
    );
    assert_eq!(
        held.text().unwrap(),
        "{\"event\":\"ready\",\"format_version\":1,\"command\":\"kinegraph serve\",\"untrusted\":true,\"url\":\"http://127.0.0.1:5463\"}\n"
    );
}
