// SPDX-License-Identifier: Apache-2.0
//! A file is JSON as RFC 8259 writes it, and no more: each allowance of the parser is refused, in a sentence of ours, where it is written.

use graphs::Rule;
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
        assert_eq!(
            refused(text),
            [finding("", 1, column, Rule::NotJson, &message)],
            "{text}"
        );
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
        assert_eq!(
            refused(text),
            [finding("", 1, column, Rule::NotJson, &message)],
            "{text}"
        );
    }
}

/// Each other kind of the parser's errors is told in its own sentence, where the parser stopped.
///
/// Scenario: a key with no colon after it; a key whose colon ends the text; an exponent's sign with no digit; an exponent with no sign and no digit; a minus sign alone; `-Infinity`; the escape `\'`; a `\u` escape of two digits; a text never closed; a colon and a comma where an item should stand; a word that JSON does not write, standing alone; a comment never closed; and an object never closed, are each parsed.
///
/// Expected behavior:
/// - each is refused with one finding at the whole file, at the line and column where the parser stopped, in the sentence of its kind.
#[test]
fn each_other_kind_of_error_is_told_in_its_own_sentence() {
    let cases: [(&str, usize, &str); 15] = [
        (r#"{"a" 1}"#, 6, "a key is not followed by a colon"),
        (r#"{"a":"#, 6, "a key has no value after its colon"),
        ("[1e+]", 5, "a number lacks a digit where JSON writes one"),
        ("[1e]", 4, "the exponent of a number has no digit"),
        ("[-]", 3, "a minus sign is not followed by a digit"),
        ("[-Infinity]", 2, "a number is written as Infinity or NaN"),
        (
            r#"["\'"]"#,
            3,
            "a text holds an escape that JSON does not write",
        ),
        (
            r#"["\u12"]"#,
            3,
            "a \\u escape is not followed by four hexadecimal digits",
        ),
        (r#"["a"#, 2, "a text has no closing double quote"),
        ("[:]", 2, "a colon follows no key"),
        ("[,]", 2, "a comma follows no item"),
        (
            "[nil ]",
            2,
            "a word stands where a value should, and JSON's words are true, false and null",
        ),
        (
            "[1 /* x",
            4,
            "a comment is never closed, and JSON has no comments",
        ),
        (r#"{"a": 1"#, 1, "an object is never closed"),
        (r#"{"a": [1, 2"#, 7, "a list is never closed"),
    ];
    for (text, column, wrong) in cases {
        let message = format!("The file is not JSON: {wrong}.");
        assert_eq!(
            refused(text),
            [finding("", 1, column, Rule::NotJson, &message)],
            "{text}"
        );
    }
}

/// A `\u` escape that writes half of a surrogate pair alone is refused, as `serde_json` refuses it, though RFC 8259's grammar writes it: no Unicode text can hold it.
///
/// Scenario: a high half alone, a low half alone, and a high half followed by a character that is no low half are each parsed.
///
/// Expected behavior:
/// - each is refused with one finding at the whole file, `not_unicode`, which says that a text holds such an escape and that no Unicode text can hold it, and not that the file is not JSON.
#[test]
fn half_of_a_surrogate_pair_alone_is_refused() {
    let message = "A text in the file holds a \\u escape that writes half of a surrogate pair alone, which no Unicode text can hold.";
    for text in [r#"["\ud800"]"#, r#"["\udc00"]"#, r#"["\ud800x"]"#] {
        let found = refused(text);
        assert_eq!(found.len(), 1, "{text}");
        assert_eq!(found[0].message, message, "{text}");
        assert_eq!(found[0].at.as_str(), "", "{text}");
        assert_eq!(found[0].rule, Rule::NotUnicode, "{text}");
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
            [finding("", 1, 1, Rule::NotJson, "The file holds no value.")]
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
        &json!({"a": null, "b": [true, false, -150, "é\n\"", [], {}]})
    );
}
