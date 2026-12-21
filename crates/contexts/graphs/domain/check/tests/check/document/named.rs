// SPDX-License-Identifier: Apache-2.0
//! What a document names, read by the names' forms before it is checked and judging nothing:
//! its workflow's name and each kind and version that its nodes write (document §1, §2).

use graphs::{KindAndVersion, WorkflowName};
use kinegraph_check::{Named, named, parse};
use serde_json::{Value, json};

use crate::document::{changed, document};

/// Returns what `document`, written out and parsed, names: its workflow's name and each kind
/// and version, as text.
fn read(document: &Value) -> (Option<String>, Vec<String>) {
    let parsed = parse(&document.to_string(), None).unwrap();
    let named: Named = named(&parsed);
    let name = named.name().map(|WorkflowName(name)| name.clone());
    let kinds = named
        .kinds()
        .iter()
        .map(|KindAndVersion(kind)| kind.clone())
        .collect();
    (name, kinds)
}

/// A document names its workflow and each kind and version that its nodes write, once each, in
/// the order first written, kinegraph's own among them.
///
/// Scenario: the document of the four kinds, which writes `transform@1` twice, with a sixth
/// node of `shop.refund@1` and a seventh of `transform@2`, which this build does not carry.
///
/// Expected behavior:
/// - it names `refunds`, and `on_start@1`, `transform@1`, `switch@1`, `wait@1`,
///   `shop.refund@1` and `transform@2`, each once.
#[test]
fn a_document_names_its_workflow_and_each_kind_that_its_nodes_write_once() {
    let refund = json!({"id": "refund", "kind": "shop.refund@1"});
    let second = json!({"id": "again", "kind": "transform@2"});
    let written = changed(document(), "/nodes/5", Some(refund));
    let written = changed(written, "/nodes/6", Some(second));
    let kinds = [
        "on_start@1",
        "transform@1",
        "switch@1",
        "wait@1",
        "shop.refund@1",
        "transform@2",
    ];
    let kinds = kinds.map(str::to_owned).to_vec();
    assert_eq!(read(&written), (Some("refunds".to_owned()), kinds));
}

/// What is not written in its name's form is left out, and the rest is read all the same.
///
/// Scenario: the document of the four kinds whose name is `Refunds`, whose first node's kind is
/// `on_start`, with no version, whose second node is a text, and whose fourth writes no kind;
/// a document whose `nodes` is an object; and a document that is a list.
///
/// Expected behavior:
/// - the first names no workflow, and `switch@1` and `transform@1`, the last node's;
/// - the second names its workflow and no kind;
/// - the list names nothing.
#[test]
fn what_is_not_written_in_its_form_is_left_out() {
    let unread = changed(document(), "/name", Some(json!("Refunds")));
    let unread = changed(unread, "/nodes/0/kind", Some(json!("on_start")));
    let unread = changed(unread, "/nodes/1", Some(json!("transform@1")));
    let unread = changed(unread, "/nodes/3/kind", None);
    let kinds = vec!["switch@1".to_owned(), "transform@1".to_owned()];
    assert_eq!(read(&unread), (None, kinds));
    let listless = changed(document(), "/nodes", Some(json!({"start": {}})));
    assert_eq!(read(&listless), (Some("refunds".to_owned()), Vec::new()));
    assert_eq!(read(&json!([])), (None, Vec::new()));
}
