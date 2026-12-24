// SPDX-License-Identifier: Apache-2.0
//! What is judged of a file's text over its bytes, beside the parser: how deep it nests, at
//! most [`DEEPEST`] levels (bounds §1), as `nesting` counts it, and, in a pass of its own, each
//! character that JSON writes nowhere, or in a text only as an escape. What stands inside a
//! text in double quotes is judged as a text's: a bracket there opens nothing.

use graphs::Rule;
use nesting::DEEPEST;

/// Returns the byte offset, the rule and the sentence of the first thing in `text` that the two
/// passes refuse, where they refuse one: a control character inside a text in double quotes; outside one, a
/// control character but the tab, the line feed and the carriage return, or any character
/// beyond ASCII; or the bracket or the brace that opens a level past [`DEEPEST`].
pub(crate) fn refused(text: &str) -> Option<(usize, (Rule, String))> {
    let character = characters(text).map(|(offset, message)| (offset, (Rule::NotJson, message)));
    match (character, nesting::past(text.as_bytes(), DEEPEST)) {
        (Some((offset, found)), Some(deep)) if offset < deep => Some((offset, found)),
        (_, Some(deep)) => Some((deep, (Rule::OutOfBounds, too_deep()))),
        (character, None) => character,
    }
}

/// Returns the byte offset and the sentence of the first character in `text` that JSON writes
/// nowhere, or in a text in double quotes only as an escape, where it holds one.
fn characters(text: &str) -> Option<(usize, String)> {
    let mut in_text = false;
    let mut escaped = false;
    for (offset, byte) in text.bytes().enumerate() {
        if in_text {
            if byte < 0x20 {
                return Some((offset, control_in_text(byte)));
            }
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_text = false;
            }
            continue;
        }
        match byte {
            b'"' => in_text = true,
            b'\t' | b'\n' | b'\r' => {}
            0x00..=0x1f => return Some((offset, control_outside(byte))),
            0x80..=0xff => return Some((offset, beyond_ascii(text, offset))),
            _ => {}
        }
    }
    None
}

/// Returns the sentence of a text that opens a level past the bound.
pub(crate) fn too_deep() -> String {
    format!(
        "The file opens more than {DEEPEST} brackets and braces outside its texts in double \
         quotes before it closes them, and a file nests {DEEPEST} levels at most."
    )
}

/// Returns the sentence of the control character `byte` inside a text in double quotes.
fn control_in_text(byte: u8) -> String {
    format!(
        "The file is not JSON: a text in double quotes holds U+{byte:04X}, a control character, \
         which JSON writes in a text only as an escape."
    )
}

/// Returns the sentence of the control character `byte` outside the texts in double quotes.
fn control_outside(byte: u8) -> String {
    format!(
        "The file is not JSON: U+{byte:04X}, a control character, stands outside its texts in \
         double quotes, where JSON's only white space is the space, the tab, the line feed and \
         the carriage return."
    )
}

/// Returns the sentence of the character beyond ASCII that `text` writes at `offset`, outside
/// its texts in double quotes. The pass meets the first byte of a character there, since every
/// byte before it outside a text is ASCII and a text ends at a quote.
fn beyond_ascii(text: &str, offset: usize) -> String {
    let character = text
        .get(offset..)
        .and_then(|rest| rest.chars().next())
        .map_or(0, u32::from);
    format!(
        "The file is not JSON: U+{character:04X} stands outside its texts in double quotes, \
         where JSON writes only ASCII."
    )
}
