// SPDX-License-Identifier: Apache-2.0
//! What the result of `convert` says of a file (converting §2): its two lists in the order of the old file, each item with its line and its place, the old line of each line of the new file, and a part of the lists where they do not fit a line.

use std::fs;

use output::ChangeWord;
use serde_json::{Value, json};

use crate::aids::{New, PACK, beside, converted, new_of};
use crate::shared::folder;

/// An old document whose keys stand in no order of the page's, with a change or a thing left on most of its lines.
const MIXED: &str = r#"{
  "colour": "red",
  "language": "en",
  "graph": {
    "output": {"b": "{{ $.input.data.id }}", "a": "$.input.data.rows[0]"},
    "input_data_schema": {"type": "object"},
    "edges": [
      {"id": "e1", "source": "start",
       "target": "large", "condition": "a > 1"}
    ],
    "nodes": [
      {"type": "if_else", "node_id": "large",
       "condition": {"op": "exists", "subject": "$.input.data.id"}},
      {"node_id": "start", "type": "source", "source": {"type": "direct"}}
    ]
  },
  "name": "refunds",
  "agent_spec_version": 4
}
"#;

/// An old scenario whose process fails with an error type of one word, and which expects the firing that holds it, each of its words on a line of its own.
const FAILING: &str = r#"{
  "name": "late",
  "expectations": {
    "firings": [
      {
        "node": "pack",
        "port": "failed",
        "payload_matcher": {
          "/type": "sold_out"
        }
      }
    ]
  },
  "node_stubs": {
    "pack": {
      "terminal": {
        "status": "failed",
        "payload": {
          "message": "None is left.",
          "type": "sold_out"
        }
      }
    }
  }
}
"#;

/// Returns the old line that the result names for the one line of `new` that holds `text`.
fn old_line(new: &New, text: &str) -> u32 {
    let lines = new.said.lines.as_ref().unwrap();
    let mut found = (new.text.lines().zip(lines)).filter(|(line, _)| line.contains(text));
    let (_, line) = found
        .next()
        .unwrap_or_else(|| panic!("{text} stands on no line"));
    assert_eq!(found.next(), None, "{text}");
    *line
}

/// The two lists are in the order of the old file, each item with the line and the pointer at which it stands there.
///
/// Scenario: an old document whose first field is one that no row names, whose output stands before its edges and these before its nodes, and whose name stands last, is converted.
///
/// Expected behavior:
/// - the changes and what is left are in the order of the lines, and on one line in the order of the text, whatever the order in which the new file holds them;
/// - at one place, two changes stand in the order of the page's table: an index that reads before the text that is read;
/// - each count is how many the list holds.
#[test]
fn the_lists_are_in_the_order_of_the_old_file() {
    let new = new_of(MIXED, &folder("order"), &json!({})).said;
    let changes: Vec<Value> = new
        .changes
        .iter()
        .map(|change| json!([change.change, change.line, change.pointer]))
        .collect();
    assert_eq!(
        json!(changes),
        json!([
            ["dropped", 3, "/language"],
            ["template_joined", 5, "/graph/output/b"],
            ["index_reads", 5, "/graph/output/a"],
            ["text_read", 5, "/graph/output/a"],
            ["dropped", 8, "/graph/edges/0/id"],
            ["choice_rewritten", 12, "/graph/nodes/0"],
        ])
    );
    let left: Vec<Value> = new
        .left
        .iter()
        .map(|left| json!([left.what, left.line, left.pointer]))
        .collect();
    assert_eq!(
        json!(left),
        json!([
            ["field", 2, "/colour"],
            ["guard", 9, "/graph/edges/0/condition"],
        ])
    );
    assert_eq!((new.changes_count, new.left_count), (6, 2));
}

/// With `--out` the result holds the old line of each line of the new file, 0 for one that came from none, and without it none.
///
/// Scenario: the same document is converted with `--out`, and each line of the new file that holds a value of the old one is read beside the line that the result names for it; then it is converted without.
///
/// Expected behavior:
/// - there is one number for each line of the new file, and none is past the old file's last line;
/// - the lines of the name, of an edge's end, of a guard, of the output's keys and of a field that is left name the lines that hold these in the old file;
/// - a line that converting writes round one value of the old file, as the `input_schema` is round the schema of the data, names that value's line;
/// - a line that holds no single old value, as a node's `with`, a switch's `cases`, a case's port and the schema of the `scope` are, is 0;
/// - without `--out` there are no `lines`.
#[test]
fn each_line_of_the_new_file_names_its_old_one() {
    let at = folder("lines");
    let new = new_of(MIXED, &at, &json!({}));
    let lines = new.said.lines.as_ref().unwrap();
    assert_eq!(lines.len(), new.text.lines().count());
    assert!(
        lines
            .iter()
            .all(|line| usize::try_from(*line).unwrap() <= MIXED.lines().count())
    );
    for (text, line) in [
        (r#""name": "refunds""#, 17),
        (r#""kinegraph": 1"#, 18),
        (r#""from": "start""#, 8),
        (r#""to": "large""#, 9),
        (r#""when": "a > 1""#, 9),
        (r#""id": "large""#, 12),
        (r#""op": "exists""#, 13),
        (r#""kind": "on_start@1""#, 14),
        (r#""colour": "red""#, 2),
        (r#""b": {"#, 5),
        (r#""input_schema": {"#, 6),
        (r#""with": {"#, 0),
        (r#""cases": ["#, 0),
        (r#""port": "true""#, 0),
        (r#""scope": {"#, 0),
    ] {
        assert_eq!(old_line(&new, text), line, "{text}");
    }

    let args = json!({"file": "old.json"});
    assert_eq!(
        converted(&args, &at).unwrap().converted.new.unwrap().lines,
        None
    );
    fs::remove_file(at.join("refunds.workflow.json")).unwrap();
}

/// The line of an error's type that takes a namespace names the line on which the old file holds its one word.
///
/// Scenario: beside a document of the packing of an order, whose kind has the namespace `shop`, an old scenario is converted with `--out`; its process fails with an error type of one word, a firing expects that type, and each of its words stands on a line of its own.
///
/// Expected behavior:
/// - in the stand-in, the line of the type that has the namespace names the line of the word in the stub's payload;
/// - in the token, the line of that type names the line of the word in the matcher.
#[test]
fn the_line_of_a_type_that_takes_a_namespace_names_that_of_its_word() {
    let at = folder("typed");
    let document = beside(&at, PACK);
    let new = new_of(FAILING, &at, &document);
    assert_eq!(old_line(&new, r#""type": "shop.sold_out""#), 20);
    assert_eq!(old_line(&new, r#""/type": "shop.sold_out""#), 9);
}

/// A part of a result holds the first items of its two lists, those of `changes` first, beside how many there are in all.
///
/// Scenario: of the document's six changes and two things left, the parts of none, of three, of seven and of eight items are taken.
///
/// Expected behavior:
/// - they hold no item, three changes, six changes and one thing left, and all;
/// - each states both counts whole.
#[test]
fn a_part_of_a_result_states_both_counts_whole() {
    let at = folder("part");
    fs::write(at.join("old.json"), MIXED).unwrap();
    let gave = converted(&json!({"file": "old.json"}), &at).unwrap();
    assert_eq!(gave.count(), 8);
    for (kept, changes, left) in [(0, 0, 0), (3, 3, 0), (7, 6, 1), (8, 6, 2)] {
        let new = gave.part(kept).new.unwrap();
        assert_eq!((new.changes.len(), new.left.len()), (changes, left));
        assert_eq!((new.changes_count, new.left_count), (6, 2));
    }
    assert_eq!(gave.part(8), gave.converted);
    let first = gave.part(1).new.unwrap().changes.remove(0);
    assert_eq!(first.change, ChangeWord::Dropped);
}
