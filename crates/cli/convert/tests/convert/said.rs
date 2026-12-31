// SPDX-License-Identifier: Apache-2.0
//! What the result of `convert` says of a file (converting §2): its two lists in the order of the old file, each item with its line and its place, the old line of each line of the new file, and a part of the lists where they do not fit a line.

use std::fs;

use output::ChangeWord;
use serde_json::{Value, json};

use crate::aids::{converted, new_of};
use crate::shared::folder;

/// An old document whose keys stand in no order of the page's, with a change or a thing left on most of its lines.
const MIXED: &str = r#"{
  "output": {"b": "{{ $.input.data.id }}", "a": "$.input.data.rows[0]"},
  "language": "en",
  "graph": {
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
  "colour": "red",
  "name": "refunds",
  "agent_spec_version": 4
}
"#;

/// The two lists are in the order of the old file, each item with the line and the pointer at which it stands there.
///
/// Scenario: an old document whose output stands first, with an object's keys, its edges before its nodes, and its name last, is converted.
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
            ["template_joined", 2, "/output/b"],
            ["index_reads", 2, "/output/a"],
            ["text_read", 2, "/output/a"],
            ["dropped", 3, "/language"],
            ["dropped", 6, "/graph/edges/0/id"],
            ["choice_rewritten", 10, "/graph/nodes/0"],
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
            ["guard", 7, "/graph/edges/0/condition"],
            ["field", 15, "/colour"],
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
/// - a line that the page adds, as the version of this format's own `input_schema` and a case's port are, is 0;
/// - without `--out` there are no `lines`.
#[test]
fn each_line_of_the_new_file_names_its_old_one() {
    let at = folder("lines");
    let new = new_of(MIXED, &at, &json!({}));
    let lines = new.said.lines.unwrap();
    assert_eq!(lines.len(), new.text.lines().count());
    assert!(
        lines
            .iter()
            .all(|line| usize::try_from(*line).unwrap() <= MIXED.lines().count())
    );
    let of = |text: &str| {
        let mut found = new
            .text
            .lines()
            .zip(&lines)
            .filter(|(line, _)| line.contains(text));
        let (_, line) = found
            .next()
            .unwrap_or_else(|| panic!("{text} stands on no line"));
        assert_eq!(found.next(), None, "{text}");
        *line
    };
    for (text, line) in [
        (r#""name": "refunds""#, 16),
        (r#""kinegraph": 1"#, 17),
        (r#""from": "start""#, 6),
        (r#""to": "large""#, 7),
        (r#""when": "a > 1""#, 7),
        (r#""id": "large""#, 10),
        (r#""op": "exists""#, 11),
        (r#""kind": "on_start@1""#, 12),
        (r#""colour": "red""#, 15),
        (r#""b": {"#, 2),
        (r#""port": "true""#, 0),
        (r#""scope": {"#, 0),
    ] {
        assert_eq!(of(text), line, "{text}");
    }

    let args = json!({"file": "old.json"});
    assert_eq!(
        converted(&args, &at).unwrap().converted.new.unwrap().lines,
        None
    );
    fs::remove_file(at.join("refunds.workflow.json")).unwrap();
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
    assert_eq!(first.change, ChangeWord::TemplateJoined);
}
