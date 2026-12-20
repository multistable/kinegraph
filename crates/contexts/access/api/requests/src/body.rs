// SPDX-License-Identifier: Apache-2.0
//! A request's body, as the fifth step judges it (API §3): its media type, then its length, then that it is one JSON object that nests no deeper than its bound.
//!
//! The nesting is counted first, outside strings, so that a body is never read deeper than its bound (bounds §1); it is then read with the JSON reader's own bound switched off, which is lower. What is not taken is described as a violation describes a value: where, what was expected, and the kind of value that was found, never the value (types §2.5).

use hyper::header::HeaderValue;
use output::MalformedDetails;
use serde::Deserialize as _;
use serde_json::{Map, Value};

/// The deepest that a body nests: twice what a value may (bounds §1).
pub(crate) const DEEPEST: usize = 256;

/// Returns whether a request whose `Content-Type` is `header`, where it has one, names JSON: `application/json`, or a type that ends in `+json`. One that names none is read as JSON.
pub(crate) fn names_json(header: Option<&HeaderValue>) -> bool {
    let Some(header) = header else {
        return true;
    };
    let Ok(text) = header.to_str() else {
        return false;
    };
    let essence = text
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    essence == "application/json" || (essence.contains('/') && essence.ends_with("+json"))
}

/// Returns the JSON object that `bytes` hold, an empty body being an empty one, where they nest no deeper than `deepest`.
///
/// # Errors
///
/// [`MalformedDetails`] of the whole body where it nests deeper, is not JSON, or is no object. A body that nests deeper is found as its first byte that is no space says: an object, an array, or `not JSON`.
pub(crate) fn object(bytes: &[u8], deepest: usize) -> Result<Map<String, Value>, MalformedDetails> {
    if bytes.is_empty() {
        return Ok(Map::new());
    }
    if nests(bytes) > deepest {
        let first = bytes
            .iter()
            .find(|byte| !matches!(byte, b' ' | b'\t' | b'\n' | b'\r'));
        let found = match first {
            Some(b'{') => "object",
            Some(b'[') => "array",
            Some(_) | None => "not JSON",
        };
        return Err(whole(
            &format!("a JSON object that nests no deeper than {deepest}"),
            found,
        ));
    }
    let mut reader = serde_json::Deserializer::from_slice(bytes);
    reader.disable_recursion_limit();
    let read = Value::deserialize(&mut reader).and_then(|value| reader.end().map(|()| value));
    match read {
        Ok(Value::Object(object)) => Ok(object),
        Ok(other) => Err(whole("a JSON object", kind(&other))),
        Err(_) => Err(whole("a JSON object", "not JSON")),
    }
}

/// Returns how deep `bytes` nest, read as JSON: the most objects and arrays open at once, outside strings.
fn nests(bytes: &[u8]) -> usize {
    let mut open = 0_usize;
    let mut deepest = 0_usize;
    let mut in_string = false;
    let mut escaped = false;
    for &byte in bytes {
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'{' | b'[' => {
                open = open.saturating_add(1);
                deepest = deepest.max(open);
            }
            b'}' | b']' => open = open.saturating_sub(1),
            _ => {}
        }
    }
    deepest
}

/// Returns the details of a body that is not taken as a whole.
fn whole(expected: &str, found: &str) -> MalformedDetails {
    MalformedDetails {
        at: String::new(),
        expected: expected.to_owned(),
        found: found.to_owned(),
    }
}

/// Returns the kind of a value, as a violation says it was found.
pub(crate) const fn kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

/// Returns the JSON Pointer (RFC 6901) to the member `key` of an object at the top.
pub(crate) fn pointer(key: &str) -> String {
    format!("/{}", key.replace('~', "~0").replace('/', "~1"))
}
