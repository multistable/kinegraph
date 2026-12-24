// SPDX-License-Identifier: Apache-2.0
//! A text that is not JSON has one finding, the first fault in it: where the pass over its bytes and the parser both refuse it, the one that stands first in the text, and the pass where both stand at one place.

use graphs::Rule;

use crate::parsing::{finding, refused};

/// Returns the sentence of a finding that the parser stopped at, from the part that says what is wrong.
fn not_json(wrong: &str) -> String {
    format!("The file is not JSON: {wrong}.")
}

/// A fault that the parser meets before the pass misjudges what follows it is the finding, and the pass says nothing false of what follows.
///
/// Scenario: a list whose one item is a double quote in single quotes; an object whose comment holds a double quote; a list whose item is a word that holds a double quote; and an object whose comment holds a character beyond ASCII, each ended by a line feed or holding one, are each parsed. After each double quote the pass takes the rest for the inside of a text, and the line feed for a control character in it. So is a text that holds a line feed after a backslash, where the escape stands before the control character; a list whose items miss a comma before a text that holds a tab; a comment that holds a double quote before an object; a text in single quotes that holds a double quote before a text that holds `é`; a comment on line 2 that holds U+2014; and a comment that holds `é` before an object.
///
/// Expected behavior:
/// - one finding each, at the whole file, where the parser stopped, in the parser's sentence: the single quote at line 1, column 2; the comment at line 2, column 3; the word at line 1, column 2; the comment at line 1, column 9; the backslash at line 1, column 4; the place after the first item, where its comma belongs, at line 1, column 3, and not the tab at column 9; the comment at line 1, column 1; the single quote at line 1, column 2; the comment at line 2, column 3; the comment at line 1, column 1.
#[test]
fn a_fault_that_the_parser_meets_first_is_the_finding() {
    let comment = not_json("it holds a comment, and JSON has none");
    let cases = [
        ("['\"']\n", 1, 2, not_json("a text is in single quotes")),
        (
            "{\n  // a 3\" pipe\n  \"size\": 3\n}\n",
            2,
            3,
            comment.clone(),
        ),
        (
            "[a\"b]\n",
            1,
            2,
            not_json("it writes what JSON does not, such as a word but true, false and null"),
        ),
        ("{\"a\": 1 // caf\u{e9}\n}", 1, 9, comment.clone()),
        (
            "[\"a\\\nb\"]",
            1,
            4,
            not_json("a text holds an escape that JSON does not write"),
        ),
        (
            "[1 2, \"a\tb\"]",
            1,
            3,
            not_json(
                "a value follows an item or a member with no comma between them, as the digits \
                 after a number's leading 0 do",
            ),
        ),
        ("// say \"hi\n{}", 1, 1, comment.clone()),
        (
            "['say \"hi', \"\u{e9}\"]",
            1,
            2,
            not_json("a text is in single quotes"),
        ),
        ("{\n  // a \u{2014} b\n  \"c\": 1\n}", 2, 3, comment.clone()),
        ("// caf\u{e9}\n{}", 1, 1, comment),
    ];
    for (text, line, column, message) in cases {
        assert_eq!(
            refused(text),
            [finding("", line, column, Rule::NotJson, &message)],
            "{text:?}"
        );
    }
}

/// A character that the pass refuses before the parser stops is the finding.
///
/// Scenario: a list whose first item is a text holding a tab, and whose second is a text in single quotes, which the parser alone refuses, is parsed.
///
/// Expected behavior:
/// - one finding, at the whole file, at the tab, line 1 and column 4, which says that a text holds U+0009.
#[test]
fn a_character_that_the_pass_refuses_first_is_the_finding() {
    let message = "The file is not JSON: a text in double quotes holds U+0009, a control character, which JSON writes in a text only as an escape.";
    assert_eq!(
        refused("[\"a\tb\", 'x']"),
        [finding("", 1, 4, Rule::NotJson, message)]
    );
}

/// Where the pass and the parser refuse a text at one place, the pass has the finding, since it names the character.
///
/// Scenario: a list whose item is `é`, outside any text, is parsed; the pass refuses the character, and the parser stops at it.
///
/// Expected behavior:
/// - one finding, at the whole file, at line 1 and column 2, which says that U+00E9 stands outside the file's texts.
#[test]
fn at_one_place_the_pass_has_the_finding() {
    let message = "The file is not JSON: U+00E9 stands outside its texts in double quotes, where JSON writes only ASCII.";
    assert_eq!(
        refused("[\u{e9}]"),
        [finding("", 1, 2, Rule::NotJson, message)]
    );
}
