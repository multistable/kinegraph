// SPDX-License-Identifier: Apache-2.0
//! A value written as one line, as the engine that kinegraph replaces writes every case: Python's `json.dumps` with `ensure_ascii`, no spaces, and keys in their order. Its text is what an answer is compared as, and what a case's id is made from.

use sha2::{Digest as _, Sha256};

use crate::json::Json;

/// How many hexadecimal digits of the question's digest an id holds.
pub(crate) const DIGEST: usize = 10;

/// Returns whether `text` is a digest as an id holds one: ten hexadecimal digits, in lower case.
pub(crate) fn is_digest(text: &str) -> bool {
    text.len() == DIGEST
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Returns `value` as one line.
pub(crate) fn line(value: &Json) -> String {
    let mut written = String::new();
    write(value, &mut written);
    written
}

/// Returns the id that a question gives: `<set>/<call>/<digest>`, the digest the first hexadecimal digits of the SHA-256 of the line of `[call, in, types]`, where `types` holds the members of the case's `types` under `/in/`, in their order.
pub(crate) fn id(set: usize, call: &str, arguments: &Json, types: &[(String, Json)]) -> String {
    let asked = Json::Array(vec![
        Json::Text(call.to_owned()),
        arguments.clone(),
        Json::Object(types.to_vec()),
    ]);
    let mut id = format!("{set}/{call}/");
    for byte in Sha256::digest(line(&asked).as_bytes())
        .iter()
        .take(DIGEST / 2)
    {
        hexadecimal(u32::from(*byte), 2, &mut id);
    }
    id
}

/// Writes `value` at the end of `written`.
fn write(value: &Json, written: &mut String) {
    match value {
        Json::Null => written.push_str("null"),
        Json::Bool(true) => written.push_str("true"),
        Json::Bool(false) => written.push_str("false"),
        Json::Number(number) => written.push_str(number),
        Json::Text(text) => quoted(text, written),
        Json::Array(items) => {
            written.push('[');
            for (n, item) in items.iter().enumerate() {
                if n > 0 {
                    written.push(',');
                }
                write(item, written);
            }
            written.push(']');
        }
        Json::Object(members) => {
            written.push('{');
            for (n, (name, item)) in members.iter().enumerate() {
                if n > 0 {
                    written.push(',');
                }
                quoted(name, written);
                written.push(':');
                write(item, written);
            }
            written.push('}');
        }
    }
}

/// Writes `text` quoted, as Python escapes it: a character outside printable ASCII as `\u` and four lower-case hexadecimal digits, one above them as its two UTF-16 halves.
fn quoted(text: &str, written: &mut String) {
    written.push('"');
    for character in text.chars() {
        match character {
            '"' => written.push_str("\\\""),
            '\\' => written.push_str("\\\\"),
            '\n' => written.push_str("\\n"),
            '\r' => written.push_str("\\r"),
            '\t' => written.push_str("\\t"),
            '\u{8}' => written.push_str("\\b"),
            '\u{c}' => written.push_str("\\f"),
            ' '..='~' => written.push(character),
            _ => {
                let mut halves = [0; 2];
                for half in character.encode_utf16(&mut halves) {
                    written.push_str("\\u");
                    hexadecimal(u32::from(*half), 4, written);
                }
            }
        }
    }
    written.push('"');
}

/// Writes the `digits` lowest hexadecimal digits of `value`, in lower case.
fn hexadecimal(value: u32, digits: u32, written: &mut String) {
    for place in (0..digits).rev() {
        written.extend(char::from_digit((value >> (place * 4)) & 0xf, 16));
    }
}
