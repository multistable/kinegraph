// SPDX-License-Identifier: Apache-2.0
//! The names of graphs whose form `written` judges, against the schema that states each, by a pattern and, of a workflow's name, a length: a judge and its schema take the same texts.

use kinegraph_graphs::{ErrorType, KindAndVersion, KindName, KindVersion, Name, WorkflowName};
use serde_json::json;

use crate::name_texts::{
    Texts, error_types, kind_names, kind_versions, kinds_and_versions, names_in_a_document,
    workflow_names,
};
use crate::schemas::validator_of_at;

/// Where the crate writes a schema that states a kind's name, its version, both, and an error type.
const WORKER: &str = "contracts/schemas/worker.v1.json";

/// Where the crate writes a schema that states a workflow's name and a name in a document.
const DOCUMENT: &str = "contracts/schemas/document.v1.json";

/// Whether a text is of a form.
type Judge = fn(&str) -> bool;

/// Texts of a name's form, in each of which `X` stands at one position, where a character is tried: inside a part or at one of its ends, or where a separator stands.
type Shapes = &'static [&'static str];

/// Returns the six names: the schema and the definition that state each, whether `written` takes a text as one, the texts of its form, and its shapes.
fn names() -> [(&'static str, &'static str, Judge, Texts, Shapes); 6] {
    [
        (
            DOCUMENT,
            "WorkflowName",
            |text| WorkflowName::written(text).is_some(),
            workflow_names(),
            &["X", "aX", "Xa", "aXb", "X-a", "a-X", "a-bX", "aX-b"],
        ),
        (
            DOCUMENT,
            "Name",
            |text| Name::written(text).is_some(),
            names_in_a_document(),
            &["X", "aX", "Xa", "aXb"],
        ),
        (
            WORKER,
            "KindName",
            |text| KindName::written(text).is_some(),
            kind_names(),
            &[
                "X", "aX", "Xa", "aXb", "Xa.b", "aX.b", "a.X", "a.bX", "a.bXc",
            ],
        ),
        (
            WORKER,
            "KindVersion",
            |text| KindVersion::written(text).is_some(),
            kind_versions(),
            &["X", "1X", "X1", "1X1"],
        ),
        (
            WORKER,
            "KindAndVersion",
            |text| KindAndVersion::written(text).is_some(),
            kinds_and_versions(),
            &[
                "X@1", "aX@1", "aX.b@1", "a.X@1", "a.bX@1", "a@X", "a.b@1X", "aX1", "a.bX1",
                "a@1X1",
            ],
        ),
        (
            WORKER,
            "ErrorType",
            |text| ErrorType::written(text).is_some(),
            error_types(),
            &["X.a", "aX.b", "a.X", "a.bX", "aXb", "a.bXc", "aXb.c"],
        ),
    ]
}

/// Returns each character that is tried at a position: the 128 of ASCII, and four outside it, a letter (`é`), a letter that lower-cases to one of ASCII's (the Kelvin sign), a digit (an Arabic-Indic one) and a line's end (U+2028).
fn every_character() -> Vec<char> {
    (0..=127_u8)
        .map(char::from)
        .chain(['\u{e9}', '\u{212a}', '\u{661}', '\u{2028}'])
        .collect()
}

/// Returns every text of at most `longest` characters, each one of `alphabet`.
fn every_text(alphabet: &[char], longest: usize) -> Vec<String> {
    let mut texts = vec![String::new()];
    let mut last = texts.clone();
    for _ in 0..longest {
        last = (last.iter())
            .flat_map(|text| alphabet.iter().map(move |next| format!("{text}{next}")))
            .collect();
        texts.extend(last.iter().cloned());
    }
    texts
}

/// The schema of each name takes the texts that are of its form and refuses those that are not, by the lists that the judges' own test reads.
///
/// Scenario: each admitted and each refused text of `name_texts.rs` is validated against the definition of its name, read alone: a workflow's name, a name in a document, a kind's name, a kind's version, a kind with its version and an error type.
///
/// Expected behavior:
/// - each admitted text passes its definition;
/// - each refused text does not.
#[test]
fn each_name_s_schema_takes_the_texts_of_its_form_and_no_other() {
    for (schema, definition, _, texts, _) in names() {
        let validator = validator_of_at(schema, definition).unwrap();
        let passes = |text: &String| validator.is_valid(&json!(text));
        let admitted: Vec<&String> = (texts.admitted.iter())
            .filter(|text| !passes(text))
            .collect();
        let refused: Vec<&String> = (texts.refused.iter()).filter(|text| passes(text)).collect();
        assert_eq!(
            (admitted, refused),
            (Vec::new(), Vec::new()),
            "{definition}"
        );
    }
}

/// A judge and the pattern of its schema agree on every short text, so a text is of a form for a reader of the schema exactly where `written` takes it.
///
/// Scenario: every text of at most five characters, each one of `a`, `A`, `0`, `_`, `-`, `.` and `@`, is validated against the definition of each of the six names and given to that name's `written`.
///
/// Expected behavior:
/// - for each name, no text passes the definition that `written` refuses, and none is refused that it takes.
#[test]
fn a_judge_and_its_pattern_agree_on_every_short_text() {
    let texts = every_text(&['a', 'A', '0', '_', '-', '.', '@'], 5);
    for (schema, definition, written, _, _) in names() {
        let validator = validator_of_at(schema, definition).unwrap();
        let differ: Vec<&String> = (texts.iter())
            .filter(|text| validator.is_valid(&json!(text)) != written(text))
            .take(5)
            .collect();
        assert_eq!(differ, Vec::<&String>::new(), "{definition}");
    }
}

/// A judge and the pattern of its schema agree on every character at each position that the shapes hold, so neither takes a character that the other refuses, such as the `+` of a version written `1.0.0+build`, and neither parts a name at a character that the other does not.
///
/// Scenario: for each of the six names, each of the 128 characters of ASCII and four outside it (`é`, the Kelvin sign, an Arabic-Indic digit and U+2028) is put where `X` stands in each of the name's shapes, which hold a position at the start, inside and at the end of a part, and the position of each separator, the hyphen, the dot and the `@`; each text is validated against the name's definition and given to its `written`.
///
/// Expected behavior:
/// - for each name, no text passes the definition that `written` refuses, and none is refused that it takes;
/// - for each name, some character is taken and some is refused, so the shapes try both.
#[test]
fn a_judge_and_its_pattern_agree_on_every_character_at_every_position() {
    let characters = every_character();
    for (schema, definition, written, _, shapes) in names() {
        let validator = validator_of_at(schema, definition).unwrap();
        let texts: Vec<String> = (shapes.iter())
            .flat_map(|shape| {
                (characters.iter()).map(move |tried| shape.replace('X', &tried.to_string()))
            })
            .collect();
        let differ: Vec<&String> = (texts.iter())
            .filter(|text| validator.is_valid(&json!(text)) != written(text))
            .take(5)
            .collect();
        assert_eq!(differ, Vec::<&String>::new(), "{definition}");
        let taken = texts.iter().filter(|text| written(text)).count();
        assert!(0 < taken && taken < texts.len(), "{definition}: {taken}");
    }
}
