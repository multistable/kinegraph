// SPDX-License-Identifier: Apache-2.0
//! A value as it crosses Temporal (Temporal runner §10): written in its canonical form as plain JSON, and read from any JSON.

use kinegraph_runner_temporal::{JSON_PLAIN, Payload, Unread, payload_of, value_of};
use serde_json::json;

use crate::plain;

/// Returns a payload of the JSON text `1`, whose encoding is `encoding`.
fn encoded(encoding: &[u8]) -> Payload {
    Payload {
        encoding: encoding.to_vec(),
        data: b"1".to_vec(),
    }
}

/// A value is written in its canonical form, encoded as plain JSON.
///
/// Scenario: payloads are written of an object whose keys are out of order and which holds `1.0`, of a text outside ASCII, of `-0` and of `1e21`.
///
/// Expected behavior:
/// - each is encoded as `json/plain`;
/// - each holds its value's canonical form: the keys in order, `1` for `1.0`, the text as it is, `0` for `-0`, and `1e+21`.
#[test]
fn a_value_is_written_in_its_canonical_form_as_plain_json() {
    let rows = [
        (json!({"b": 1, "a": [1.0, "x"]}), r#"{"a":[1,"x"],"b":1}"#),
        (json!("é"), r#""é""#),
        (json!(-0.0), "0"),
        (json!(1e21), "1e+21"),
    ];
    for (value, text) in rows {
        let payload = payload_of(&value).unwrap();
        assert_eq!(payload.encoding, JSON_PLAIN, "{text}");
        assert_eq!(String::from_utf8(payload.data).unwrap(), text);
    }
}

/// Any JSON is read, and a value that is written is read back as itself.
///
/// Scenario: payloads of plain JSON are read that hold spaces around a value, keys out of order, `1.0`, an escaped text and null; then an object, a text, `2.5` and null are each written and read back.
///
/// Expected behavior:
/// - each is read as the value that its text writes;
/// - each value written is read back as itself.
#[test]
fn any_json_is_read() {
    let rows = [
        (r#" {"b": 1, "a": 2} "#, json!({"a": 2, "b": 1})),
        ("1.0", json!(1.0)),
        (r#""\u00e9""#, json!("é")),
        ("null", json!(null)),
    ];
    for (text, value) in rows {
        assert_eq!(value_of(&plain(text)), Ok(value), "{text}");
    }
    let written = [
        json!({"a": [1, "x"]}),
        json!("é"),
        json!(2.5),
        json!(null),
    ];
    for value in written {
        let again = value_of(&payload_of(&value).unwrap());
        assert_eq!(again, Ok(value));
    }
}

/// A payload that is not one JSON text encoded as plain JSON is unread, with its case.
///
/// Scenario: payloads are read encoded as `binary/plain`, with no encoding, of a text that is no JSON, of two values, and of a list 300 deep.
///
/// Expected behavior:
/// - the first two are not plain JSON;
/// - the next two are not JSON;
/// - the last nests too deep.
#[test]
fn a_payload_that_is_not_one_json_text_is_unread_with_its_case() {
    let deep = format!("{}{}", "[".repeat(300), "]".repeat(300));
    let rows = [
        (encoded(b"binary/plain"), Unread::NotPlainJson),
        (encoded(b""), Unread::NotPlainJson),
        (plain("{"), Unread::NotJson),
        (plain("1 2"), Unread::NotJson),
        (plain(&deep), Unread::TooDeep),
    ];
    for (payload, unread) in rows {
        assert_eq!(value_of(&payload), Err(unread), "{payload:?}");
    }
}
