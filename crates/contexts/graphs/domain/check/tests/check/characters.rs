// SPDX-License-Identifier: Apache-2.0
//! A file writes no control character in a text, and outside its texts no white space but JSON's four and no character beyond ASCII: each is refused where it stands, before anything of the file is parsed.

use kinegraph_check::parse;
use serde_json::json;

use crate::parsing::{finding, refused};

/// Returns the sentence of the control character `code` inside a text.
fn in_text(code: &str) -> String {
    format!(
        "The file is not JSON: a text in double quotes holds U+{code}, a control character, which JSON writes in a text only as an escape."
    )
}

/// Returns the sentence of the control character `code` outside the texts.
fn control_outside(code: &str) -> String {
    format!(
        "The file is not JSON: U+{code}, a control character, stands outside its texts in double quotes, where JSON's only white space is the space, the tab, the line feed and the carriage return."
    )
}

/// Returns the sentence of the character `code`, beyond ASCII, outside the texts.
fn beyond_ascii(code: &str) -> String {
    format!(
        "The file is not JSON: U+{code} stands outside its texts in double quotes, where JSON writes only ASCII."
    )
}

/// Each control character in a text is refused where it stands, after a backslash too.
///
/// Scenario: a tab, U+0000 and U+001F inside a text, a tab inside a key, and a line feed after a backslash inside a text are each parsed.
///
/// Expected behavior:
/// - each is refused with one finding at the whole file, at the character, which names it.
#[test]
fn a_control_character_in_a_text_is_refused_where_it_stands() {
    let cases = [
        ("[\"a\tb\"]", 4, "0009"),
        ("[\"\u{0}\"]", 3, "0000"),
        ("[\"a\u{1f}\"]", 4, "001F"),
        ("{\"a\tb\": 1}", 4, "0009"),
        ("[\"a\\\nb\"]", 5, "000A"),
    ];
    for (text, column, code) in cases {
        assert_eq!(
            refused(text),
            [finding("", 1, column, &in_text(code))],
            "{text:?}"
        );
    }
}

/// Outside a text, each control character but JSON's three, each white space beyond ASCII and a byte-order mark are refused where they stand.
///
/// Scenario: a vertical tab, a form feed, U+0085, U+00A0, U+2028 and U+3000 between two items, U+0000 after the value, and a byte-order mark before it are each parsed.
///
/// Expected behavior:
/// - each is refused with one finding at the whole file, at the character, which names it.
#[test]
fn outside_a_text_only_json_s_white_space_and_ascii_stand() {
    let cases = [
        ("[1,\u{b}2]", 4, control_outside("000B")),
        ("[1,\u{c}2]", 4, control_outside("000C")),
        ("[1]\u{0}", 4, control_outside("0000")),
        ("[1,\u{85}2]", 4, beyond_ascii("0085")),
        ("[1,\u{a0}2]", 4, beyond_ascii("00A0")),
        ("[1,\u{2028}2]", 4, beyond_ascii("2028")),
        ("[1,\u{3000}2]", 4, beyond_ascii("3000")),
        ("\u{feff}[1]", 1, beyond_ascii("FEFF")),
    ];
    for (text, column, message) in cases {
        assert_eq!(
            refused(text),
            [finding("", 1, column, &message)],
            "{text:?}"
        );
    }
}

/// A text holds every character but a control character as it stands, and a key alike.
///
/// Scenario: a list of a text and an object whose key and value hold DEL, U+0085, U+00A0, U+2028, U+3000, a byte-order mark and `é`, written as they are, is parsed.
///
/// Expected behavior:
/// - the text is parsed into the value that it writes.
#[test]
fn a_text_holds_every_character_but_a_control_character() {
    let held = "\u{7f}\u{85}\u{a0}\u{2028}\u{3000}\u{feff}\u{e9}";
    let text = format!("[\"{held}\", {{\"{held}\": \"{held}\"}}]");
    let parsed = parse(&text, None).unwrap();
    assert_eq!(parsed.value(), &json!([held, {held: held}]));
}
