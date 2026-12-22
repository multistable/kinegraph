// SPDX-License-Identifier: Apache-2.0
//! A pointer is written as its text, read through the parse, and its schema is a string with the RFC's pattern, which takes what the parse reads and nothing else.

use kinegraph_pointer::Pointer;
use proptest::prop_assert_eq;
use proptest::test_runner::TestRunner;
use regex::Regex;
use schemars::JsonSchema;
use serde_json::{Value, json};

/// A pointer is written by serde as its text, and read back through the parse, which refuses what writes no pointer.
///
/// Scenario: the pointer `/a~1b/0` is written by `serde_json` and read back; then the texts `a` and `/~2` are read as pointers.
///
/// Expected behavior:
/// - it is written as the string `"/a~1b/0"`;
/// - that string is read as the same pointer;
/// - `a` and `/~2` are refused, each with the parse's reason.
#[test]
fn a_pointer_is_written_as_its_text_and_read_through_the_parse() {
    let pointer = Pointer::root().key("a/b").index(0);
    let written = serde_json::to_value(&pointer).unwrap();
    assert_eq!(written, json!("/a~1b/0"));
    assert_eq!(serde_json::from_value::<Pointer>(written).unwrap(), pointer);
    for (text, why) in [
        ("a", "a JSON Pointer is empty, or starts with `/`"),
        (
            "/~2",
            "the `~` at byte 1 is followed by neither `0` nor `1`",
        ),
    ] {
        let refused = serde_json::from_value::<Pointer>(json!(text)).unwrap_err();
        assert_eq!(refused.to_string(), why, "{text}");
    }
}

/// A pointer's schema is a string with the RFC's pattern, and stands inline where a schema holds one.
///
/// Scenario: the schema of `Pointer` is generated.
///
/// Expected behavior:
/// - it is of the type `string`, with the pattern `^(/([^~/]|~[01])*)*$`;
/// - it is inlined, so a schema that holds a pointer gains no definition of it.
#[test]
fn the_schema_is_a_string_with_the_rfc_s_pattern() {
    let schema = schemars::schema_for!(Pointer);
    assert_eq!(schema.get("type"), Some(&json!("string")));
    assert_eq!(schema.get("pattern"), Some(&json!("^(/([^~/]|~[01])*)*$")));
    assert!(Pointer::inline_schema());
}

/// The schema's pattern, as the `regex` crate reads it, takes a text where the parse reads one, and refuses it where the parse refuses it.
///
/// Scenario: every text of at most five characters of `/`, `~`, `0`, `1` and `a`, 3,906 in all, then 256 generated texts of any characters, are each matched by the pattern and parsed.
///
/// Expected behavior:
/// - the pattern matches a text where the parse reads it, and no other.
#[test]
fn the_pattern_takes_what_the_parse_reads() {
    let schema = schemars::schema_for!(Pointer);
    let pattern = Regex::new(schema.get("pattern").and_then(Value::as_str).unwrap()).unwrap();
    let mut texts = vec![String::new()];
    let mut longest = vec![String::new()];
    for _ in 0..5 {
        longest = (longest.iter())
            .flat_map(|text| "/~01a".chars().map(move |next| format!("{text}{next}")))
            .collect();
        texts.extend(longest.iter().cloned());
    }
    assert_eq!(texts.len(), 3_906);
    for text in texts {
        assert_eq!(
            pattern.is_match(&text),
            text.parse::<Pointer>().is_ok(),
            "{text}"
        );
    }
    TestRunner::default()
        .run(&"(?s).{0,8}", |text| {
            prop_assert_eq!(pattern.is_match(&text), text.parse::<Pointer>().is_ok());
            Ok(())
        })
        .unwrap();
}
