// SPDX-License-Identifier: Apache-2.0
//! What a leaf that ran says: the line of its result, the line of a refusal of its own, and the `ready` of one that stays, each written as a caller reads it (command line §1, §2, §5).

use kinegraph_cli_runtime::{print_event, ready_event, refusal_line, result_line};
use output::{
    Event, Layer, LeafDescription, Line, Migrated, ProgramRefusal, Readied, ServeReady,
    SettingRefusal, SettingsRefused, StoreUnreachable,
};
use serde_json::{Map, Value, json};

use crate::planted::TREE;
use crate::streams::Gone;

/// Returns the planted leaf of `path`.
fn planted(path: &str) -> &'static LeafDescription {
    TREE.leaf(path).unwrap()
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

/// A leaf that stays opens with its `ready`, of the line's command, written as one line.
///
/// Scenario: `serve`'s `ready` with its address is written on a stream that takes it, and on one that refuses every write.
///
/// Expected behavior:
/// - the stream holds `ready`, the line's version, `kinegraph serve` and the address as `url`, byte for byte, with its one line feed;
/// - on the stream that refuses, what the system said is given back, and nothing is a fault.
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
}
