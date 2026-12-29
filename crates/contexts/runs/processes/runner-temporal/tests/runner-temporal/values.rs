// SPDX-License-Identifier: Apache-2.0
//! A value as it crosses Temporal (Temporal runner §10): written in its canonical form as plain JSON, and read as one JSON text in which no object names a key twice and nothing nests deeper than 256 (temporal §10).

use kinegraph_runner_temporal::{Unread, encoded, value_of};
use runs::JSON_PLAIN;
use serde_json::{Value, json};

use crate::{BINARY, encoded_as, plain};

/// A value is written in its canonical form, encoded as plain JSON.
///
/// Scenario: values are written of an object whose keys are out of order and which holds `1.0`, of a text outside ASCII, of `-0` and of `1e21`.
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
        let written = encoded(&value).unwrap();
        assert_eq!(written.encoding, JSON_PLAIN, "{text}");
        assert_eq!(String::from_utf8(written.data).unwrap(), text);
    }
}

/// A JSON text is read as the value that it writes, and a value that is written is read back as itself.
///
/// Scenario: texts of plain JSON are read that hold spaces around a value, keys out of order, `1.0`, an escaped text, null, one key in two objects, and lists nested 256 deep, the bound; then an object, a text, `2.5` and null are each written and read back.
///
/// Expected behavior:
/// - each is read as the value that its text writes;
/// - each value written is read back as itself.
#[test]
fn a_json_text_is_read_as_the_value_that_it_writes() {
    let (deepest, deepest_value) = nested(256);
    let rows = [
        (r#" {"b": 1, "a": 2} "#.to_owned(), json!({"a": 2, "b": 1})),
        ("1.0".to_owned(), json!(1.0)),
        (r#""\u00e9""#.to_owned(), json!("é")),
        ("null".to_owned(), json!(null)),
        (
            r#"{"a": {"k": 1}, "b": [{"k": 2}]}"#.to_owned(),
            json!({"a": {"k": 1}, "b": [{"k": 2}]}),
        ),
        (deepest, deepest_value),
    ];
    for (text, value) in rows {
        assert_eq!(value_of(&plain(&text)), Ok(value), "{text}");
    }
    let written = [json!({"a": [1, "x"]}), json!("é"), json!(2.5), json!(null)];
    for value in written {
        let again = value_of(&encoded(&value).unwrap());
        assert_eq!(again, Ok(value));
    }
}

/// Returns lists nested `depth` levels around the number 1, as text and as the value that it writes.
fn nested(depth: usize) -> (String, Value) {
    let text = format!("{}1{}", "[".repeat(depth), "]".repeat(depth));
    let value = (0..depth).fold(json!(1), |inner, _| json!([inner]));
    (text, value)
}

/// Data that is not one JSON text in plain JSON is unread, with its case.
///
/// Scenario: data is read encoded as `binary/plain`, with no encoding, of a text that is no JSON, of two values, of lists nested 257 deep, one past the bound, and of a list 300 deep.
///
/// Expected behavior:
/// - the first two are not plain JSON;
/// - the next two are not JSON;
/// - the last two nest too deep.
#[test]
fn data_that_is_not_one_json_text_in_plain_json_is_unread_with_its_case() {
    let (deeper, _) = nested(257);
    let deep = format!("{}{}", "[".repeat(300), "]".repeat(300));
    let rows = [
        (encoded_as(BINARY, "1"), Unread::NotPlainJson),
        (encoded_as(b"", "1"), Unread::NotPlainJson),
        (plain("{"), Unread::NotJson),
        (plain("1 2"), Unread::NotJson),
        (plain(&deeper), Unread::TooDeep),
        (plain(&deep), Unread::TooDeep),
    ];
    for (data, unread) in rows {
        assert_eq!(value_of(&data), Err(unread), "{data:?}");
    }
}

/// An object that names a key twice is unread, wherever it stands, and after what is read before it: a key named twice in data that nests too deep or is no JSON is not reached.
///
/// Scenario: data is read of an object that names `a` twice; of a list whose object names `k` twice, the second as `\u006b`; of an object 256 deep, the bound, under `o` and 254 lists, that names `k` twice; of an object that names `a` twice and nests one level past the bound; and of an object that names `a` twice and is left open.
///
/// Expected behavior:
/// - the first three name a key twice;
/// - the fourth nests too deep, and the last is not JSON.
///
/// It breaks where the runner reads a value as `serde_json` does, which keeps the later of a key named twice.
#[test]
fn an_object_that_names_a_key_twice_is_unread() {
    let deepest = format!(
        "{{\"o\":{}{{\"k\":1,\"k\":2}}{}}}",
        "[".repeat(254),
        "]".repeat(254)
    );
    let (deeper, _) = nested(256);
    let deeper = format!(r#"{{"a": 1, "a": {deeper}}}"#);
    let rows = [
        (r#"{"a": 1, "a": 2}"#.to_owned(), Unread::KeyNamedTwice),
        (
            r#"[{"k": 1, "\u006b": 2}]"#.to_owned(),
            Unread::KeyNamedTwice,
        ),
        (deepest, Unread::KeyNamedTwice),
        (deeper, Unread::TooDeep),
        (r#"{"a": 1, "a": 2"#.to_owned(), Unread::NotJson),
    ];
    for (text, unread) in rows {
        assert_eq!(value_of(&plain(&text)), Err(unread), "{text}");
    }
}
