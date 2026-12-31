// SPDX-License-Identifier: Apache-2.0
//! `convert`, run as whoever holds files of the old format runs it: each of its examples as it is written, with the next action that its line names; a scenario whose node fails with an error type of one word, which `test` passes once it is converted; its refusals `not_converted`, whose place in a file that is no JSON is the one that `check` gives, and `invalid_argument` of an `--out` that would be written over a file of its own; a file of this format; a guard of each operator, which `check` passes once it is converted; and a result past its line, whose whole `--out` holds.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::ran::{ran, ran_as_written};
use crate::shared::folder;

/// An old document of the workflow `refunds`: a start, then a greeting, whose type the old format carried itself.
const OLD: &str = r#"{
  "agent_spec_version": 4,
  "name": "refunds",
  "graph": {
    "input_data_schema": {"type": "object", "properties": {"name": {"type": "string"}}, "required": ["name"]},
    "nodes": [
      {"node_id": "start", "type": "source", "source": {"type": "direct"}},
      {"node_id": "greet", "type": "agent_task", "name": {"$path": "$.input.data.name"}}
    ],
    "edges": [{"source": "start", "target": "greet"}]
  }
}
"#;

/// An old scenario of the document that `init refunds` writes.
const LATE: &str = r#"{
  "name": "someone is greeted late",
  "input": {"name": "Ada"},
  "node_stubs": {"greet": {"type": "effect", "output": {"greeting": "Hello, Ada."}}},
  "expectations": {"run_status": "COMPLETED"}
}
"#;

/// Returns a folder of the test `name`'s own, as the system resolves it, that holds what the examples of `convert` name: `refunds.json`, an old document, with a lock file of its kinds beside it; `late.json`, an old scenario; and `refunds`, the project that `init refunds` writes.
fn holding(name: &str) -> PathBuf {
    let at = fs::canonicalize(folder(name)).unwrap();
    assert_eq!(ran(&["init", "refunds"], &at, &[]).1, Some(0));
    fs::copy(
        at.join("refunds/kinds.lock.json"),
        at.join("kinds.lock.json"),
    )
    .unwrap();
    fs::write(at.join("refunds.json"), OLD).unwrap();
    fs::write(at.join("late.json"), LATE).unwrap();
    at
}

/// Returns the one next action of `line`, as it is written.
fn next(line: &Value) -> &str {
    let actions = line["next_actions"].as_array().unwrap();
    assert_eq!(actions.len(), 1, "{line}");
    actions[0]["command"].as_str().unwrap()
}

/// Each example of `convert` runs as it is written, and so does the next action that its line names, which judges the new file.
///
/// Scenario: from a folder that holds an old document, an old scenario and the project that `init refunds` writes, each example that `describe convert` gives is run as it is written, then the next action of its line; a new document is taken away before the next example.
///
/// Expected behavior:
/// - each writes its file, `refunds.workflow.json` twice and then `late.scenario.json`, and answers `ok` with the two paths and what the file is, and exits 0;
/// - the first leaves the node of the old format's own type, and its next action is `check`, which refuses that node's kind; the second leaves nothing, and `check` passes;
/// - the third's next action is `test`, which passes.
#[test]
fn each_example_of_convert_runs_as_it_is_written() {
    let at = holding("converting-examples");
    let (described, _) = ran(&["describe", "convert"], &at, &[]);
    let examples = described["result"]["leaf"]["examples"].as_array().unwrap();
    let expected = [
        (
            "refunds.json",
            "refunds.workflow.json",
            "document",
            json!([{"line": 8, "pointer": "/graph/nodes/1/type", "what": "kind"}]),
            6,
        ),
        (
            "refunds.json",
            "refunds.workflow.json",
            "document",
            json!([]),
            0,
        ),
        ("late.json", "late.scenario.json", "scenario", json!([]), 0),
    ];
    assert_eq!(examples.len(), expected.len());

    for (example, (from, to, what, left, judged)) in examples.iter().zip(expected) {
        let example = example.as_str().unwrap();
        let (line, exit) = ran_as_written(example, &at, &[]);
        assert_eq!((exit, &line["ok"]), (Some(0), &json!(true)), "{line}");
        let path = |name: &str| cli_runtime::cut_path(&at.join(name));
        assert_eq!(
            line["result"],
            json!({"from": path(from), "what": what, "to": path(to), "changes": [], "changes_count": 0, "left": left, "left_count": left.as_array().unwrap().len()}),
            "{example}"
        );
        let judge = if what == "scenario" { "test" } else { "check" };
        assert_eq!(
            next(&line),
            format!("kinegraph {judge} {}", at.join(to).display())
        );
        let (line, exit) = ran_as_written(next(&line), Path::new("/"), &[]);
        assert_eq!(exit, Some(judged), "{line}");
        if judged == 6 {
            assert_eq!(line["error"]["reason"], "document_refused");
            assert_eq!(
                line["error"]["details"]["findings"][0]["at"],
                "/nodes/1/kind"
            );
        }
        fs::remove_file(at.join(to)).unwrap();
    }
}

/// A scenario whose effect fails with an error type of one word passes `test` once it is converted, beside a lock file whose kind states that type with the kind's namespace before it.
///
/// Scenario: from a folder that holds a lock file whose `shop.pack@1`, an effect, states the failure `shop.sold_out` alone, an old document of a start and a packing is converted, with that kind named for the packing's type; then an old scenario, whose stub of the packing fails with `sold_out` and which expects the run to fail, is converted beside the new document; and the next action of its line is run.
///
/// Expected behavior:
/// - of the scenario nothing is changed and nothing is left, and its stand-in fails with `shop.sold_out`;
/// - the next action is `test`, which passes the one scenario, and exits 0.
#[test]
fn a_converted_scenario_that_fails_with_one_word_passes_the_test() {
    let at = fs::canonicalize(folder("converting-one-word")).unwrap();
    let kind = json!({
        "manifest": 1, "kind": "shop.pack", "version": "1", "shape": "effect",
        "description": "Pack an order.",
        "config": {"type": "object", "additionalProperties": false},
        "ports": {"main": {"schema": {"type": "object"}}},
        "failures": {"shop.sold_out": {"description": "None is left."}},
    });
    let document = json!({"agent_spec_version": 4, "name": "orders", "graph": {
        "nodes": [
            {"node_id": "start", "type": "source", "source": {"type": "direct"}},
            {"node_id": "pack", "type": "agent_task"},
        ],
        "edges": [{"source": "start", "target": "pack"}],
    }});
    let scenario = json!({
        "name": "an order that cannot be packed",
        "input": {"data": {}},
        "node_stubs": {"pack": {"type": "effect", "error": {"type": "sold_out", "message": "None is left."}}},
        "expectations": {"run_status": "FAILED"},
    });
    for (name, file) in [
        ("kinds.lock.json", json!({"lock": 1, "kinds": [kind]})),
        ("orders.json", document),
        ("sold.json", scenario),
    ] {
        fs::write(at.join(name), file.to_string()).unwrap();
    }

    let words = ["convert", "orders.json", "--kind", "agent_task=shop.pack@1"];
    let (line, exit) = ran(&words, &at, &[]);
    assert_eq!(exit, Some(0), "{line}");
    let words = ["convert", "sold.json", "--document", "orders.workflow.json"];
    let (line, exit) = ran(&words, &at, &[]);
    assert_eq!(exit, Some(0), "{line}");
    let said = ["changes", "left"].map(|list| &line["result"][list]);
    assert_eq!(said, [&json!([]), &json!([])], "{line}");
    assert!(next(&line).starts_with("kinegraph test "), "{line}");
    let (line, exit) = ran_as_written(next(&line), Path::new("/"), &[]);
    assert_eq!(exit, Some(0), "{line}");
    assert_eq!(line["result"]["passed"], 1, "{line}");
    let new = fs::read(at.join("sold.scenario.json")).unwrap();
    let new: Value = serde_json::from_slice(&new).unwrap();
    assert_eq!(
        new["stand_ins"]["pack"]["error"]["type"], "shop.sold_out",
        "{new}"
    );
}

/// A file that is not converted is `not_converted`, with why, and exits as an input that is invalid.
///
/// Scenario: `convert` is given a file that is no JSON, an old scenario without `--document`, and an old scenario beside a document whose start makes the run's input from its event.
///
/// Expected behavior:
/// - each is refused as `not_converted`, naming its file, and exits 6;
/// - the first is `not_json`, at its line and its column, to which its fix points; the second `not_old`, whose fix names `--document`; and the third `input_by_mapping`, naming the trigger, whose fix names `event`;
/// - nothing is written.
#[test]
fn a_file_that_is_not_converted_says_why() {
    let at = holding("converting-refused");
    fs::write(at.join("words.json"), "{\n  words\n}").unwrap();
    let mapped = r#"{"kinegraph":1,"name":"mapped","nodes":[{"id":"start","kind":"on_start@1","with":{"event_schema":{"type":"object"},"input_mapping":{}}},{"id":"pause","kind":"wait@1","with":{"duration_seconds":60}}],"edges":[{"from":"start","to":"pause"}]}"#;
    fs::write(at.join("mapped.json"), mapped).unwrap();
    let path = |name: &str| cli_runtime::cut_path(&at.join(name));
    let stood = fs::read_dir(&at).unwrap().count();

    for (words, details, fix) in [
        (
            &["convert", "words.json"][..],
            json!({"path": path("words.json"), "why": "not_json", "line": 2, "column": 3}),
            "`line` and `column`",
        ),
        (
            &["convert", "late.json"],
            json!({"path": path("late.json"), "why": "not_old"}),
            "`--document`",
        ),
        (
            &["convert", "late.json", "--document", "mapped.json"],
            json!({"path": path("late.json"), "why": "input_by_mapping", "trigger": "start"}),
            "`event`",
        ),
    ] {
        let (line, exit) = ran(words, &at, &[]);
        assert_eq!(exit, Some(6), "{line}");
        assert_eq!(line["error"]["reason"], "not_converted", "{line}");
        assert_eq!(line["error"]["details"], details, "{line}");
        assert!(line["fix"].as_str().unwrap().contains(fix), "{line}");
    }
    assert_eq!(fs::read_dir(&at).unwrap().count(), stood);
}

/// `convert` places what keeps a file from being JSON where `check` places it: the two read a file by one rule, each in its own code.
///
/// Scenario: `check` and `convert` are each given a file that is no JSON, or that no document may be: with a word that is none, a comma with nothing after it, a value after the last, a text and a list that do not end, a number that opens with 0, a key named twice on a line that a carriage return ends, a list nested past the bound, and nothing at all, some of them after characters of several bytes.
///
/// Expected behavior:
/// - `check` refuses each as `document_refused` with one finding, and `convert` as `not_converted`, as `not_json`;
/// - the line and the column of the two are the same.
#[test]
fn check_and_convert_place_a_fault_of_json_alike() {
    let at = fs::canonicalize(folder("converting-placed")).unwrap();
    let deep = format!("{{\"é\":\n {}", "[".repeat(300));
    for text in [
        "{\n  words\n}",
        "{\"é\": tru}",
        "{\"é\": \"é\",}",
        "{\n  \"name\": \"é\", 7\n}",
        "{}\n {}",
        "{\"name\": \"refunds",
        "{\"nodes\":\n [1, 2}",
        "{\"n\": 01}",
        "{\"é\": 1,\r\n \"é\": 2}",
        &deep,
        "",
    ] {
        fs::write(at.join("fault.workflow.json"), text).unwrap();
        let (checked, _) = ran(&["check", "fault.workflow.json"], &at, &[]);
        let (converted, _) = ran(&["convert", "fault.workflow.json"], &at, &[]);
        let (checked, converted) = (&checked["error"], &converted["error"]);
        assert_eq!(checked["reason"], "document_refused", "{text}");
        assert_eq!(checked["details"]["count"], 1, "{text}");
        assert_eq!(converted["reason"], "not_converted", "{text}");
        assert_eq!(converted["details"]["why"], "not_json", "{text}");
        let place = |at: &Value| (at["line"].as_u64().unwrap(), at["column"].as_u64().unwrap());
        assert_eq!(
            place(&converted["details"]),
            place(&checked["details"]["findings"][0]),
            "{text}"
        );
    }
}

/// `--out` names no file that `convert` reads or writes: the leaf is refused, and each of its files is as it was.
///
/// Scenario: an old document is converted with `--out` naming it, and naming the new document; and an old scenario with `--out` naming the document that it is given with.
///
/// Expected behavior:
/// - each is `invalid_argument` of `--out`, and exits 2;
/// - the three files hold what they held, and no new file stands.
#[test]
fn the_file_of_out_is_none_that_convert_reads_or_writes() {
    let at = holding("converting-over");
    let document = "refunds/refunds.workflow.json";
    let names = ["refunds.json", "late.json", document];
    let held = || names.map(|name| fs::read_to_string(at.join(name)).unwrap());
    let stood = held();
    for words in [
        &["convert", "refunds.json", "--out", "refunds.json"][..],
        &["convert", "refunds.json", "--out", "refunds.workflow.json"],
        &[
            "convert",
            "late.json",
            "--document",
            document,
            "--out",
            document,
        ],
    ] {
        let (line, exit) = ran(words, &at, &[]);
        assert_eq!(exit, Some(2), "{line}");
        assert_eq!(line["error"]["reason"], "invalid_argument", "{line}");
        assert_eq!(line["error"]["details"]["argument"], "--out", "{line}");
    }
    assert_eq!(held(), stood);
    for new in ["refunds.workflow.json", "late.scenario.json"] {
        assert!(!at.join(new).exists(), "{new}");
    }
}

/// An old guard of each of the 22 operators is, once it is converted, a predicate that `check` passes: the operators that `convert` writes are those that the check reads, each with the same keys beside it.
///
/// Scenario: an old document of a start and of 22 waits, each with a guard of another operator over the input, whose schema gives each subject a type that the operator takes, is converted, and `check` is run as the next action names it.
///
/// Expected behavior:
/// - nothing is changed and nothing is left, and each wait's guard is the old one, key for key;
/// - `check` passes the document.
#[test]
fn a_converted_guard_of_each_operator_passes_the_check() {
    let at = fs::canonicalize(folder("converting-guards")).unwrap();
    let (id, cents, note) = ("$.input.data.id", "$.input.data.cents", "$.input.data.note");
    let test = json!({"op": "exists", "subject": id});
    let mut guards = vec![
        json!({"op": "and", "conditions": [test, test]}),
        json!({"op": "or", "conditions": [test, test]}),
        json!({"op": "not", "condition": test}),
        json!({"op": "in", "subject": id, "value": ["a", "b"]}),
        json!({"op": "not_in", "subject": id, "value": ["a", "b"]}),
        json!({"op": "matches", "subject": id, "value": "^r-[0-9]+$"}),
    ];
    for op in [
        "greater_than",
        "greater_than_or_equal",
        "less_than",
        "less_than_or_equal",
    ] {
        guards.push(json!({"op": op, "subject": cents, "value": 100}));
    }
    for op in [
        "equals",
        "not_equals",
        "contains",
        "not_contains",
        "starts_with",
        "ends_with",
    ] {
        guards.push(json!({"op": op, "subject": id, "value": "r"}));
    }
    for op in [
        "exists",
        "not_exists",
        "is_null",
        "is_not_null",
        "is_truthy",
        "is_falsy",
    ] {
        guards.push(json!({"op": op, "subject": note}));
    }
    assert_eq!(guards.len(), 22);
    let mut nodes =
        vec![json!({"node_id": "start", "type": "source", "source": {"type": "direct"}})];
    let mut edges = Vec::new();
    for (number, guard) in guards.iter().enumerate() {
        let id = format!("wait-{number}");
        edges.push(json!({"source": "start", "target": id}));
        nodes.push(json!({"node_id": id, "type": "wait", "duration_seconds": 60, "when": guard}));
    }
    let schema = json!({
        "type": "object",
        "properties": {"id": {"type": "string"}, "cents": {"type": "integer"}, "note": {"type": ["string", "null"]}},
        "required": ["id", "cents"],
    });
    let old = json!({"agent_spec_version": 4, "name": "guarded", "graph": {
        "input_data_schema": schema, "nodes": nodes, "edges": edges,
    }});
    fs::write(at.join("old.json"), old.to_string()).unwrap();

    let (line, exit) = ran(&["convert", "old.json"], &at, &[]);
    assert_eq!(exit, Some(0), "{line}");
    let counts = (
        &line["result"]["changes_count"],
        &line["result"]["left_count"],
    );
    assert_eq!(counts, (&json!(0), &json!(0)), "{line}");
    let new = fs::read(at.join("guarded.workflow.json")).unwrap();
    let new: Value = serde_json::from_slice(&new).unwrap();
    let nodes = new["nodes"].as_array().unwrap().iter().skip(1);
    let written: Vec<Value> = nodes.map(|node| node["when"].clone()).collect();
    assert_eq!(written, guards);
    let (line, exit) = ran_as_written(next(&line), Path::new("/"), &[]);
    assert_eq!(exit, Some(0), "{line}");
}

/// A file of this format is answered with its path and what it is, and no next action, and nothing is written, not at `--out` either.
///
/// Scenario: `convert` is given the document that `init refunds` wrote, with `--out`.
///
/// Expected behavior:
/// - it answers `ok`, with `from` and `what` alone and no next action, and exits 0;
/// - no file stands at `--out`.
#[test]
fn a_file_of_this_format_is_answered_and_nothing_is_written() {
    let at = holding("converting-current");
    let document = "refunds/refunds.workflow.json";
    let (line, exit) = ran(&["convert", document, "--out", "out.json"], &at, &[]);
    assert_eq!((exit, &line["ok"]), (Some(0), &json!(true)), "{line}");
    let from = cli_runtime::cut_path(&at.join(document));
    assert_eq!(line["result"], json!({"from": from, "what": "document"}));
    assert_eq!(line["next_actions"], json!([]));
    assert!(!at.join("out.json").exists());
}

/// A result past its line is given in part, and `--out` holds it whole, with the old line of each line of the new file.
///
/// Scenario: an old document of a start and 400 edges, each with an id, which goes, is converted; then, into another folder, with `--out`; then with `--out` naming a folder that does not stand.
///
/// Expected behavior:
/// - the first line is no longer than 8,192 bytes, with `result_cut` true, both counts whole, the first of the changes in the order of the file, and `check` as its one next action;
/// - the second's result names the file of `--out`, which holds each of the 400 changes and one number for each line of the new file, and its next action is `check` of the new file;
/// - the third is `write_refused`, of the file of `--out`, and exits 4.
#[test]
fn a_result_past_its_line_is_whole_in_the_file_of_out() {
    let at = holding("converting-cut");
    let edges: Vec<Value> = (0..400)
        .map(|number| json!({"id": format!("e{number}"), "source": "start", "target": format!("n{number}")}))
        .collect();
    let old = json!({"agent_spec_version": 4, "name": "wide", "graph": {
        "nodes": [{"node_id": "start", "type": "source", "source": {"type": "direct"}}],
        "edges": edges,
    }});
    fs::write(at.join("wide.json"), old.to_string()).unwrap();

    let (line, exit) = ran(&["convert", "wide.json"], &at, &[]);
    assert_eq!(
        (exit, &line["result_cut"]),
        (Some(0), &json!(true)),
        "{line}"
    );
    assert!(line.to_string().len() <= 8192);
    let result = &line["result"];
    assert_eq!(
        (&result["changes_count"], &result["left_count"]),
        (&json!(400), &json!(0))
    );
    let changes = result["changes"].as_array().unwrap();
    assert!(!changes.is_empty() && changes.len() < 400);
    assert_eq!(
        changes[0],
        json!({"change": "dropped", "line": 1, "pointer": "/graph/edges/0/id"})
    );
    assert_eq!(
        next(&line),
        format!(
            "kinegraph check {}",
            at.join("wide.workflow.json").display()
        )
    );

    let words = [
        "convert",
        "wide.json",
        "--dir",
        "new",
        "--out",
        "whole.json",
    ];
    let (line, exit) = ran(&words, &at, &[]);
    assert_eq!(exit, Some(0), "{line}");
    assert_eq!(
        line["result"]["out"],
        json!(cli_runtime::cut_path(&at.join("whole.json")))
    );
    let new = at.join("new/wide.workflow.json");
    assert_eq!(next(&line), format!("kinegraph check {}", new.display()));
    let whole: Value = serde_json::from_slice(&fs::read(at.join("whole.json")).unwrap()).unwrap();
    assert_eq!(whole["changes"].as_array().unwrap().len(), 400);
    let lines = fs::read_to_string(&new).unwrap().lines().count();
    assert_eq!(whole["lines"].as_array().unwrap().len(), lines);

    let words = [
        "convert",
        "wide.json",
        "--dir",
        "again",
        "--out",
        "none/whole.json",
    ];
    let (line, exit) = ran(&words, &at, &[]);
    assert_eq!(
        (exit, &line["error"]["reason"]),
        (Some(4), &json!("write_refused")),
        "{line}"
    );
}
