// SPDX-License-Identifier: Apache-2.0
//! A converted document that holds nothing left passes the check, and a converted scenario beside it passes its rehearsal, each through the leaf that judges it, run as the next action of `convert` names it.

use std::fs;
use std::path::Path;

use kinegraph_cli_convert::Gave;
use serde_json::{Map, Value, json};

use crate::aids::{LOCK, converted};
use crate::shared::folder;

/// An old document of the workflow `refunds`: a start by name, a choice by the amount, a wait before a large refund, and the refund, a kind that the project's own worker carries.
const DOCUMENT: &str = r#"{
  "agent_spec_version": 4,
  "name": "refunds",
  "display_name": "Refunds",
  "description": "Refund an order, a large one after a day.",
  "graph": {
    "schema_version": "4.0",
    "input_data_schema": {
      "type": "object",
      "properties": {"order_id": {"type": "string"}, "cents": {"type": "integer"}},
      "required": ["order_id", "cents"]
    },
    "nodes": [
      {"node_id": "start", "type": "source", "source": {"type": "direct", "_id": "start"}},
      {"node_id": "large", "type": "if_else",
       "condition": {"op": "greater_than", "subject": "$.input.data.cents", "value": 100000}},
      {"node_id": "a-day", "type": "wait", "duration_seconds": 86400},
      {"node_id": "about", "type": "transform", "join_rule": "none_failed_min_one_success",
       "expression": "{\"order\": $.input.data.order_id}"},
      {"node_id": "refund", "type": "ctx_shop_refund",
       "order_id": {"$path": "$.steps.about.output.value.order"},
       "retry": {"maximum_attempts": 2, "initial_interval_seconds": 5}}
    ],
    "edges": [
      {"id": "e1", "source": "start", "target": "large"},
      {"id": "e2", "source": "large", "source_port": "true", "target": "a-day"},
      {"id": "e3", "source": "large", "source_port": "false", "target": "about"},
      {"id": "e4", "source": "a-day", "target": "about"},
      {"id": "e5", "source": "about", "target": "refund"}
    ],
    "output": {"refund": {"$path": "$.steps.refund.output.refund_id"}, "text": "Order {{ $.input.data.order_id }}"}
  }
}
"#;

/// An old scenario of [`DOCUMENT`]: a large refund, whose run waits a day and completes.
const SCENARIO: &str = r#"{
  "name": "A large refund waits a day",
  "virtual_start_at": "2026-01-02T03:04:05Z",
  "source": "start",
  "input": {"data": {"order_id": "o1", "cents": 250000}, "artifacts": []},
  "node_stubs": {"refund": {"type": "effect", "output": {"refund_id": "r1"}, "after": "PT0S"}},
  "timer_policy": "auto",
  "expectations": {
    "run_status": "COMPLETED",
    "firings": [
      {"node": "a-day", "port": "main"},
      {"node": "refund", "port": "main", "payload_matcher": {"/refund_id": "r1"}}
    ]
  }
}
"#;

/// Returns the arguments of the leaf that the next action of `gave` names, which is to be `leaf`, of one path.
fn judging(gave: &Gave, leaf: &str) -> Map<String, Value> {
    let [action] = &gave.next_actions[..] else {
        panic!("not one next action: {:?}", gave.next_actions);
    };
    let path = action.command.strip_prefix(&format!("kinegraph {leaf} "));
    json!({"path": [path.unwrap()]})
        .as_object()
        .cloned()
        .unwrap()
}

/// Returns what `convert` gives when it runs with `args` in `at`, which is to leave nothing of the old file.
fn whole(args: &Value, at: &Path) -> Gave {
    let gave = converted(args, at).unwrap();
    let left = gave.converted.new.as_ref().map(|new| new.left.clone());
    assert_eq!(left, Some(Vec::new()));
    gave
}

/// A converted document that holds nothing left passes `check`, and a converted scenario beside it passes `test`.
///
/// Scenario: an old document of a start, a choice, a wait, a transform and an effect of the project's own, with a schema, a retry, a join and an output, is converted into a folder that holds the lock file of the effect's kind; the leaf `check` runs as the next action names it; then an old scenario of the document, with a stub of the effect and what it expects, is converted beside the new document; and the leaf `test` runs as its next action names it.
///
/// Expected behavior:
/// - neither holds anything left;
/// - `check` refuses nothing, and names the one document;
/// - `test` rehearses the one scenario, which passes.
#[test]
fn a_converted_document_passes_the_check_and_its_scenario_the_rehearsal() {
    let at = folder("passes");
    fs::write(at.join("old.json"), DOCUMENT).unwrap();
    fs::write(at.join("late.json"), SCENARIO).unwrap();
    fs::write(at.join("kinds.lock.json"), LOCK).unwrap();

    let gave = whole(&json!({"file": "old.json"}), &at);
    let checked = cli_graphs::Leaf::Check
        .ran(&judging(&gave, "check"), &|| None)
        .unwrap_or_else(|refusal| panic!("the check refuses it: {refusal:?}"));
    let cli_graphs::Gave::Checked(checked) = checked else {
        panic!("not what `check` gives: {checked:?}");
    };
    assert_eq!(checked.documents.get(), 1);

    let args = json!({"file": "late.json", "document": "refunds.workflow.json"});
    let gave = whole(&args, &at);
    let passed = cli_rehearsals::Leaf::Test
        .ran(&judging(&gave, "test"), &|| None)
        .unwrap_or_else(|refusal| panic!("the rehearsal does not pass: {refusal:?}"));
    assert_eq!(passed.result.passed, 1);
}
