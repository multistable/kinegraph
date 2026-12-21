// SPDX-License-Identifier: Apache-2.0
//! A text, a key's among them, is written with the fewest escapes: one form for each character, however it was written.

use crate::written::written;

/// A character written escaped and written as it is gives one form, which is the character itself.
///
/// Scenario: an object whose key and value are `é`, `A`, `/` and U+1F600 is written twice: once with each character escaped, once with each as it is.
///
/// Expected behavior:
/// - both are written alike;
/// - each character is written as it is, U+1F600 as its four bytes of UTF-8 and `/` with no backslash.
#[test]
fn a_character_escaped_and_as_it_is_is_written_as_it_is() {
    let escaped = r#"{"\u00e9\u0041\/\ud83d\ude00": "\u00e9\u0041\/\ud83d\ude00"}"#;
    let plain = "{\"éA/\u{1f600}\": \"éA/\u{1f600}\"}";
    let expected = "{\"éA/\u{1f600}\":\"éA/\u{1f600}\"}";
    assert_eq!(written(escaped), expected);
    assert_eq!(written(plain), expected);
}

/// A control character is escaped by its short form where JSON has one, and by four lower-case hexadecimal digits where it has none; no other character is escaped but `"` and `\`.
///
/// Scenario: a text of U+0000, the five controls that JSON names, U+000B, U+001F, U+007F, U+2028, `"` and `\` is written.
///
/// Expected behavior:
/// - U+0000, U+000B and U+001F are written `\u0000`, `\u000b` and `\u001f`;
/// - backspace, tab, line feed, form feed and carriage return are written `\b`, `\t`, `\n`, `\f` and `\r`;
/// - U+007F and U+2028 are written as they are;
/// - `"` and `\` are written `\"` and `\\`.
#[test]
fn a_control_character_is_escaped_in_its_shortest_form() {
    let text = r#""\u0000\b\t\n\f\r\u000B\u001F\u007F\u2028\"\\""#;
    let expected = "\"\\u0000\\b\\t\\n\\f\\r\\u000b\\u001f\u{7f}\u{2028}\\\"\\\\\"";
    assert_eq!(written(text), expected);
}
