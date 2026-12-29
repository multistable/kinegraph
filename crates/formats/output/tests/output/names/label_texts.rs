// SPDX-License-Identifier: Apache-2.0
//! A label's text against the schema that states it (starts §1), and what is said of one that is not of its form: the type of labels and its schema take the same texts, but for one past a value's bound, which the schema cannot state.

use std::collections::BTreeMap;

use kinegraph_output::{MalformedDetails, MalformedFound};
use releases::Labels;
use serde_json::{Value, json};

use crate::schemas::validator_of_at;

/// Where the crate writes a schema that states labels.
const START: &str = "contracts/schemas/start.v1.json";

/// Returns whether labels are made of one whose text is `text`.
fn taken(text: &str) -> bool {
    let name = "note".parse();
    name.is_ok_and(|name| Labels::new(BTreeMap::from([(name, text.to_owned())])).is_some())
}

/// The schema of labels takes each text that the type takes, and refuses each that it refuses, at each position of a character: U+0000 alone is refused.
///
/// Scenario: each of the 128 characters of ASCII and four outside it (`é`, U+0085, U+2028 and U+10FFFF) is put at the start, inside and at the end of a text, and alone; each text, and an empty one, is made a label's and validated against the definition `Labels` of the schema of `start`, read alone.
///
/// Expected behavior:
/// - no text passes the definition that the type refuses, and none is refused that it takes;
/// - the texts refused are the four that hold U+0000.
#[test]
fn a_label_s_text_and_its_schema_refuse_u_0000_alone() {
    let validator = validator_of_at(START, "Labels").unwrap();
    let texts: Vec<String> = (0..=127_u8)
        .map(char::from)
        .chain(['\u{e9}', '\u{85}', '\u{2028}', '\u{10ffff}'])
        .flat_map(|tried| {
            [
                format!("{tried}ab"),
                format!("a{tried}b"),
                format!("ab{tried}"),
                tried.to_string(),
            ]
        })
        .chain([String::new()])
        .collect();

    let differ: Vec<&String> = (texts.iter())
        .filter(|text| validator.is_valid(&json!({ "note": text })) != taken(text))
        .collect();
    assert_eq!(differ, Vec::<&String>::new());
    let refused: Vec<&String> = texts.iter().filter(|text| !taken(text)).collect();
    assert_eq!(refused, ["\0ab", "a\0b", "ab\0", "\0"]);
}

/// Of a body's labels, the first in the order of their names whose text is not of its form is named at its place, with the whole form of a label's text, whichever part of it the text breaks.
///
/// Scenario: a body holds the labels `c`, whose text holds U+0000, `b`, whose text is past a value's bound by one byte, and `a`, whose text is of its form, written in that order; then the same without `b`; then `a` alone; and a body with no labels.
///
/// Expected behavior:
/// - the first is named at `/labels/b` and the second at `/labels/c`, each expecting "text with no U+0000, of at most 1048576 bytes written as JSON with its quotes", found a string;
/// - of the other two nothing is said.
#[test]
fn the_first_label_out_of_form_is_named_with_the_whole_form() {
    let details = |body: Value| {
        MalformedDetails::label_out_of_form(body.as_object().unwrap())
            .map(|details: MalformedDetails| json!(details))
    };
    let past = "x".repeat(Labels::MOST_TEXT_BYTES - 1);
    let named = |at: &str| {
        Some(json!({
            "at": at,
            "expected": "text with no U+0000, of at most 1048576 bytes written as JSON with its quotes",
            "found": MalformedFound::Kind(found::Found::String),
        }))
    };

    assert_eq!(
        details(json!({"labels": {"c": "a\0b", "b": past, "a": "x"}})),
        named("/labels/b")
    );
    assert_eq!(
        details(json!({"labels": {"c": "a\0b", "a": "x"}})),
        named("/labels/c")
    );
    assert_eq!(details(json!({"labels": {"a": "x"}})), None);
    assert_eq!(details(json!({"workflow": "orders"})), None);
}
