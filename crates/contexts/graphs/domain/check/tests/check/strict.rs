// SPDX-License-Identifier: Apache-2.0
//! A file is JSON as RFC 8259 writes it, and no more: each allowance of the parser is refused, in a sentence of ours, where it is written.

use kinegraph_check::parse;
use serde_json::json;

use crate::parsing::{finding, refused};

/// What is wrong where a value follows another with no comma between them.
const NO_COMMA: &str = "a value follows an item or a member with no comma between them, as the digits after a number's leading 0 do";

/// What is wrong where something follows the one value.
const FOLLOWS: &str = "something follows the one value that it holds";

/// Each of the parser's allowances beyond JSON is refused, with one finding at the whole file, where the parser stopped.
///
/// Scenario: thirteen texts, each JSON but for one allowance: a comment, a comma after the last item, a text in single quotes, a key with no quotes, a number in hexadecimal, with a plus sign, with no digit before or after its point, `NaN`, a word that JSON does not write, two items with no comma, two values, and an escape that JSON does not write.
///
/// Expected behavior:
/// - each is refused with one finding at the whole file, saying in our words what is wrong, at the line and column where the parser stopped.
#[test]
fn each_allowance_beyond_json_is_refused_where_it_is_written() {
    let cases: [(&str, usize, &str); 13] = [
        (
            r#"{"a": 1 // one"#,
            9,
            "it holds a comment, and JSON has none",
        ),
        (
            r#"{"a": [1, 2,]}"#,
            12,
            "a comma follows the last item of a list or an object",
        ),
        (r"{'a': 1}", 2, "a text is in single quotes"),
        (r"{a: 1}", 2, "a key is not a text in double quotes"),
        (r#"{"a": 0x1F}"#, 7, "a number is written in hexadecimal"),
        (r#"{"a": +1}"#, 7, "a number opens with a plus sign"),
        (
            r#"{"a": .5}"#,
            7,
            "a number has no digit before or after its decimal point",
        ),
        (
            r#"{"a": NaN}"#,
            7,
            "it writes what JSON does not, such as a word but true, false and null",
        ),
        (
            r#"{"a": nil}"#,
            7,
            "it writes what JSON does not, such as a word but true, false and null",
        ),
        (r#"{"a": 1 "b": 2}"#, 8, NO_COMMA),
        (r#"{"a": 1} {"b": 2}"#, 10, FOLLOWS),
        (
            r#"{"a": "\x41"}"#,
            8,
            "a text holds an escape that JSON does not write",
        ),
        (r#"{"a": [1, 2"#, 7, "a list is never closed"),
    ];
    for (text, column, wrong) in cases {
        let message = format!("The file is not JSON: {wrong}.");
        assert_eq!(refused(text), [finding("", 1, column, &message)], "{text}");
    }
}

/// What stands out of its place is told in a sentence that is true of every text where the parser stops so.
///
/// Scenario: a closing bracket and a comma after the one value; a closing brace and a closing bracket after a key's colon; a number that opens with 0 before another digit; and a closing bracket after a member, are each parsed.
///
/// Expected behavior:
/// - each is refused with one finding at the whole file, where the parser stopped, in a sentence true of it: something follows the one value; a closing brace or bracket stands where no object or list can close; a value follows an item with no comma, as the digits after a leading 0 do; something stands in an object where a key, a comma or its closing brace belongs.
#[test]
fn what_stands_out_of_its_place_is_told_as_it_stands() {
    let cases: [(&str, usize, &str); 6] = [
        ("[1]]", 4, FOLLOWS),
        ("[1],", 4, FOLLOWS),
        (
            r#"{"a": }"#,
            7,
            "a closing brace stands where no object can close",
        ),
        (
            r#"{"a": ]}"#,
            7,
            "a closing bracket stands where no list can close",
        ),
        ("[01]", 3, NO_COMMA),
        (
            r#"{"a": 1 ]}"#,
            9,
            "something stands in an object where a key, a comma or its closing brace belongs",
        ),
    ];
    for (text, column, wrong) in cases {
        let message = format!("The file is not JSON: {wrong}.");
        assert_eq!(refused(text), [finding("", 1, column, &message)], "{text}");
    }
}

/// A `\u` escape that writes half of a surrogate pair alone is refused as text that is not JSON.
///
/// Scenario: a high half alone, a low half alone, and a high half followed by a character that is no low half are each parsed.
///
/// Expected behavior:
/// - each is refused with one finding at the whole file, which says that the escape writes no character.
#[test]
fn half_of_a_surrogate_pair_alone_is_not_json() {
    let message = "The file is not JSON: a \\u escape writes no character, as half of a surrogate pair alone does.";
    for text in [r#"["\ud800"]"#, r#"["\udc00"]"#, r#"["\ud800x"]"#] {
        let found = refused(text);
        assert_eq!(found.len(), 1, "{text}");
        assert_eq!(found[0].message, message, "{text}");
        assert_eq!(found[0].at.as_str(), "", "{text}");
    }
}

/// A text that holds no value is refused at its start.
///
/// Scenario: an empty text and a text of white space alone are parsed.
///
/// Expected behavior:
/// - each is refused with one finding at the whole file, at line 1 and column 1, which says that it holds no value.
#[test]
fn a_text_with_no_value_is_refused() {
    for text in ["", " \n\t "] {
        assert_eq!(
            refused(text),
            [finding("", 1, 1, "The file holds no value.")]
        );
    }
}

/// JSON's every form is parsed into the value that it writes.
///
/// Scenario: an object of null, both booleans, a number, a text with escapes, an empty list, an empty object and a list of each, with white space of every kind between, is parsed.
///
/// Expected behavior:
/// - the value is the one that the text writes, each escape read as its character.
#[test]
fn every_form_of_json_is_parsed_into_its_value() {
    let text = "{\r\n\t\"a\": null, \"b\": [true, false, -1.5e2, \"\\u00e9\\n\\\"\", [], {}]\n}";
    let parsed = parse(text, None).unwrap();
    assert_eq!(
        parsed.value(),
        &json!({"a": null, "b": [true, false, -150.0, "é\n\"", [], {}]})
    );
}
