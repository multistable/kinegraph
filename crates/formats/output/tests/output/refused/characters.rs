// SPDX-License-Identifier: Apache-2.0
//! Files planted with a name that holds a character outside the classes that its page gives, a capital or a space at the start or past it, or a name or a group of it left empty.

use serde_json::json;

use super::documents::document;
use super::manifests::{effect, process, trigger};
use super::passed;
use crate::schemas::File;

/// A document's schema refuses a name with a character outside the classes that the document page gives.
///
/// Scenario: a document that passes is planted, one at a time, with a capital or a space at the start of or past the start of a kind's namespace, its name and its version, a node's id and the workflow's name.
///
/// Expected behavior:
/// - each of the documents is refused.
#[test]
fn a_name_in_a_document_with_a_character_outside_its_classes_is_refused() {
    let document_cases = [
        (
            "a capital in a namespace",
            "/nodes/1",
            "kind",
            json!("shOp.refund@1"),
        ),
        (
            "a space in a namespaced name",
            "/nodes/1",
            "kind",
            json!("shop.re fund@1"),
        ),
        (
            "a space in a name of kinegraph's own",
            "/nodes/1",
            "kind",
            json!("re fund@1"),
        ),
        (
            "a space in a version",
            "/nodes/1",
            "kind",
            json!("shop.refund@1 0"),
        ),
        ("a space in a node's id", "/nodes/1", "id", json!("re fund")),
        (
            "a namespace that opens with a space",
            "/nodes/1",
            "kind",
            json!(" shop.refund@1"),
        ),
        (
            "a space in a namespace",
            "/nodes/1",
            "kind",
            json!("sh op.refund@1"),
        ),
        (
            "a workflow's name that opens with a capital",
            "",
            "name",
            json!("Refunds"),
        ),
        (
            "a capital in a workflow's name past a hyphen",
            "",
            "name",
            json!("re-Funds"),
        ),
        (
            "a space in a workflow's name",
            "",
            "name",
            json!("re funds"),
        ),
        (
            "a space in a workflow's name past a hyphen",
            "",
            "name",
            json!("re-fu nds"),
        ),
    ];

    assert_eq!(
        passed(File::Document, &document(), &document_cases),
        Ok(Vec::new())
    );
}

/// A manifest's schema refuses a kind, a version or the name of a process's message with a character outside the classes that the manifest page gives.
///
/// Scenario: an effect and a trigger that pass are planted, one at a time, with a capital or a space at the start of or past the start of a kind's namespace and its name, and a space in a version; and a process that passes with a message whose name holds a space, and with one whose name is empty.
///
/// Expected behavior:
/// - each of the manifests is refused.
#[test]
fn a_name_in_a_manifest_with_a_character_outside_its_classes_is_refused() {
    let effect_cases = [
        ("a capital in a namespace", "", "kind", json!("shOp.refund")),
        ("a space in a name", "", "kind", json!("shop.re fund")),
        ("a space in a version", "", "version", json!("1 0")),
        (
            "a namespace that opens with a capital",
            "",
            "kind",
            json!("Shop.refund"),
        ),
        (
            "a namespace that opens with a space",
            "",
            "kind",
            json!(" shop.refund"),
        ),
        ("a space in a namespace", "", "kind", json!("sh op.refund")),
        (
            "a space in a name of kinegraph's own",
            "",
            "kind",
            json!("re fund"),
        ),
    ];
    let trigger_cases = [
        (
            "a namespace that opens with a capital",
            "",
            "kind",
            json!("Tickets.x"),
        ),
        ("a capital in a namespace", "", "kind", json!("tiCkets.x")),
        ("a space in a name", "", "kind", json!("tickets.x y")),
        (
            "a namespace that opens with a space",
            "",
            "kind",
            json!(" tickets.x"),
        ),
        ("a space in a namespace", "", "kind", json!("tick ets.x")),
    ];
    let process_cases = [
        (
            "a space in a message's name",
            "",
            "messages",
            json!({"pick up": {"type": "object"}}),
        ),
        (
            "an empty name of a message",
            "",
            "messages",
            json!({"": {"type": "object"}}),
        ),
    ];

    assert_eq!(
        passed(File::Manifest, &effect(), &effect_cases),
        Ok(Vec::new())
    );
    assert_eq!(
        passed(File::Manifest, &trigger(), &trigger_cases),
        Ok(Vec::new())
    );
    assert_eq!(
        passed(File::Manifest, &process(), &process_cases),
        Ok(Vec::new())
    );
}

/// A document's schema refuses a name left empty, and a workflow's name with an empty group.
///
/// Scenario: a document that passes is planted, one at a time, with an empty workflow name, a workflow name that ends with a hyphen, an empty node id and an empty port on an edge.
///
/// Expected behavior:
/// - each of the documents is refused.
#[test]
fn a_name_left_empty_or_with_an_empty_group_is_refused() {
    let cases = [
        ("an empty workflow name", "", "name", json!("")),
        (
            "a workflow name that ends with a hyphen",
            "",
            "name",
            json!("refund-"),
        ),
        ("an empty node id", "/nodes/1", "id", json!("")),
        ("an empty port on an edge", "/edges/0", "port", json!("")),
    ];

    assert_eq!(passed(File::Document, &document(), &cases), Ok(Vec::new()));
}
