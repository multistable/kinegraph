// SPDX-License-Identifier: Apache-2.0
//! The listing against the table of command line §7 that states it, and against the definition that the crate writes for it.

use kinegraph_output::{FirstWord, Group, LeafItem, LeafResult, Listing};
use serde_json::{Value, json};

use crate::schemas::complaints_of_at;
use crate::tables::{quoted, table};

/// The page that states the listing, as the repository holds it.
const CLI: &str = include_str!("../../../../../../docs/spec/cli.md");

/// Returns the words in backticks of the cells of the listing's row whose first cell is `given`: what `result` holds, and what each item holds.
fn row(given: &str) -> (Vec<String>, Vec<String>) {
    let rows = table(CLI, "| Given | `result` holds | Each item holds |").unwrap();
    let cells = rows
        .into_iter()
        .find(|cells| cells[1].starts_with(given))
        .unwrap();
    (quoted(&cells[2]), quoted(&cells[3]))
}

/// The listing writes the members of §7's table: `groups`, each with `first_words` alone, of `word` and `description`, where no word is given; and `leaves`, of `path` and `description`, where the first words of paths are given; and each passes its definition.
///
/// Scenario: a listing of one group of two first words, and a listing of one leaf, are written, and their members are compared with the words in backticks of the table's two rows; then each, a later listing, and listings of both members, of none and of groups that are a number, are judged by the definition.
///
/// Expected behavior:
/// - the first writes `groups`, each group `first_words` alone, and each first word `word` and `description`, as the row of no word names them first;
/// - the second writes `leaves`, each leaf `path` and `description`, as the row of the first words names them;
/// - each passes `Listing` in `results.v1.json`, which the listing names as its schema, and so does a listing of a later build under one key of its own, `workflows`; a listing that writes both members, or none, or groups that are no list, does not.
#[test]
fn the_listing_writes_the_members_of_section_7() {
    let groups = Listing::Groups(vec![Group {
        first_words: vec![
            FirstWord {
                word: "serve".to_owned(),
                description: "Start a server.".to_owned(),
            },
            FirstWord {
                word: "runs".to_owned(),
                description: "Start runs, and read them.".to_owned(),
            },
        ],
    }]);
    let leaves = Listing::Leaves(vec![LeafItem {
        path: "runs start".to_owned(),
        description: "Start a run.".to_owned(),
    }]);
    let groups = serde_json::to_value(&groups).unwrap();
    let leaves = serde_json::to_value(&leaves).unwrap();

    let (held, items) = row("no word");
    assert_eq!(held[..2], ["groups", "first_words"]);
    assert_eq!(items[..2], ["word", "description"]);
    assert_eq!(
        groups,
        json!({"groups": [{"first_words": [
            {"word": "serve", "description": "Start a server."},
            {"word": "runs", "description": "Start runs, and read them."},
        ]}]})
    );
    let (held, items) = row("the first words of paths");
    assert_eq!(held[0], "leaves");
    assert_eq!(items[..2], ["path", "description"]);
    assert_eq!(
        leaves,
        json!({"leaves": [{"path": "runs start", "description": "Start a run."}]})
    );
    let (file, definition) = Listing::SCHEMA.split_once("#/$defs/").unwrap();
    let path = format!("contracts/schemas/{file}");
    let complaints = |value: &Value| complaints_of_at(&path, definition, value).unwrap();
    assert_eq!(complaints(&groups), Vec::<String>::new());
    assert_eq!(complaints(&leaves), Vec::<String>::new());
    let both = json!({"groups": groups["groups"], "leaves": leaves["leaves"]});
    assert_ne!(complaints(&both), Vec::<String>::new());
    assert_ne!(complaints(&json!({})), Vec::<String>::new());
    assert_eq!(complaints(&json!({"workflows": []})), Vec::<String>::new());
    assert_ne!(complaints(&json!({"groups": 1})), Vec::<String>::new());
}
