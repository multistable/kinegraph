// SPDX-License-Identifier: Apache-2.0
//! The fields that each object of a document takes, and no other (document §1 to §3, §7, 1):
//! the version of the format, a description and a label in their forms, and on a node of a start, a
//! transform, a switch or a wait no field of work done in attempts or of a connection (kinds §1).

use graphs::Rule;
use serde_json::json;

use crate::document::{changed, document, found, refused, refused_with};

/// A field that an object does not take is refused where it is written, in the document, a
/// node, an edge, a configuration and a case alike.
///
/// Scenario: the document is given `title`, the wait `lable`, an edge `guard`, the transform's
/// configuration `values`, and the switch's case `if`.
///
/// Expected behavior:
/// - one finding at each, which names the object and the field.
#[test]
fn a_field_that_an_object_does_not_take_is_refused_where_it_is_written() {
    let fields = [
        ("/title", "A document takes no field \"title\"."),
        ("/nodes/3/lable", "A node takes no field \"lable\"."),
        ("/edges/0/guard", "An edge takes no field \"guard\"."),
        (
            "/nodes/1/with/values",
            "The configuration of a transform takes no field \"values\".",
        ),
        (
            "/nodes/2/with/cases/0/if",
            "A case of a switch takes no field \"if\".",
        ),
    ];
    for (at, message) in fields {
        assert_eq!(
            refused_with(at, Some(json!(1))),
            [found(at, Rule::FieldNotTaken, message)]
        );
    }
}

/// A document states the version of its format, which is `1`, written as any number of that
/// value.
///
/// Scenario: the version is removed, written `2`, and written `"1"`; and, in a document that is
/// taken, `1.0`.
///
/// Expected behavior:
/// - no version: one finding at the root, which names `kinegraph`;
/// - `2` and `"1"`: one finding at the version;
/// - `1.0` is the version 1.
#[test]
fn a_document_states_the_version_1_of_its_format() {
    let message = "A document states \"kinegraph\", and this one does not.";
    assert_eq!(
        refused_with("/kinegraph", None),
        [found("", Rule::FieldNotStated, message)]
    );
    let message = "This format is at version 1, and the document states another.";
    for version in [json!(2), json!("1")] {
        assert_eq!(
            refused_with("/kinegraph", Some(version)),
            [found("/kinegraph", Rule::WrongFormatVersion, message)]
        );
    }
    let fraction = changed(document(), "/kinegraph", Some(json!(1.0)));
    assert!(crate::document::checked(&fraction).is_ok());
}

/// A description is text, and a label text of 120 characters at most.
///
/// Scenario: the document's description is a number, the wait's description a list, and its
/// label, in turn, 121 characters of `é` and a number; and, in a document that is taken, a
/// label of 120 characters of `é`.
///
/// Expected behavior:
/// - one finding at each field that is refused, the wait's first, as the file writes it;
/// - a label of 120 characters of two bytes each is taken.
#[test]
fn a_description_is_text_and_a_label_at_most_120_characters() {
    let document = changed(document(), "/description", Some(json!(1)));
    let document = changed(document, "/nodes/3/description", Some(json!([])));
    let text = "This field holds text, and this value is not text.";
    let expected = [
        found("/nodes/3/description", Rule::WrongForm, text),
        found("/description", Rule::WrongForm, text),
    ];
    assert_eq!(refused(&document), expected);
    let message = "A label is text of 120 characters at most, and this value is not.";
    for (label, rule) in [
        (json!("\u{e9}".repeat(121)), Rule::OutOfBounds),
        (json!(1), Rule::WrongForm),
    ] {
        assert_eq!(
            refused_with("/nodes/3/label", Some(label)),
            [found("/nodes/3/label", rule, message)]
        );
    }
    let label = json!("\u{e9}".repeat(120));
    let labelled = changed(crate::document::document(), "/nodes/3/label", Some(label));
    assert!(crate::document::checked(&labelled).is_ok());
}

/// A node of the four kinds takes no `retry` and no `timeout_seconds`, since none of them does
/// its work in attempts, and no `connection`, since none acts under one.
///
/// Scenario: the wait is given `retry`, `timeout_seconds` and `connection`.
///
/// Expected behavior:
/// - one finding at each, which names the kind.
#[test]
fn a_node_of_the_four_kinds_takes_no_retry_timeout_or_connection() {
    let document = changed(document(), "/nodes/3/retry", Some(json!({"attempts": 2})));
    let document = changed(document, "/nodes/3/timeout_seconds", Some(json!(5)));
    let document = changed(document, "/nodes/3/connection", Some(json!("shop")));
    let attempts = |field: &str| {
        format!(
            "A node of \"wait@1\" takes no \"{field}\", since its kind's work is not done in attempts."
        )
    };
    let expected = [
        found("/nodes/3/retry", Rule::FieldNotTaken, &attempts("retry")),
        found(
            "/nodes/3/timeout_seconds",
            Rule::FieldNotTaken,
            &attempts("timeout_seconds"),
        ),
        found(
            "/nodes/3/connection",
            Rule::FieldNotTaken,
            "A node of \"wait@1\" takes no \"connection\", since its kind acts under none.",
        ),
    ];
    assert_eq!(refused(&document), expected);
}
