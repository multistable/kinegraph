// SPDX-License-Identifier: Apache-2.0
//! A digest, read from a text and from JSON, and written back as it was read (deployments §1).

use kinegraph_graphs::{Digest, NotADigest};
use serde_json::{Value, json};

/// Returns a text of the form, whose 64 digits are each hexadecimal digit in turn, four times.
fn written() -> String {
    format!("sha256:{}", "0123456789abcdef".repeat(4))
}

/// Returns texts that are no digest: an empty one, the hash's name alone, the digits alone, 63 and 65 digits, digits in upper case, the hash's name in upper case, another hash's name, a letter past `f` and a space in place of the last digit, the characters just before `0`, just after `9` and just before `a` in place of the last digit, no colon, a space before the hash's name, a whole digest followed by a line feed and by a space, and a letter with an accent, of two bytes, in place of the last two digits.
fn refused() -> [String; 18] {
    let digits = "a".repeat(64);
    let short = "a".repeat(63);
    [
        String::new(),
        "sha256:".to_owned(),
        digits.clone(),
        format!("sha256:{short}"),
        format!("sha256:{digits}0"),
        format!("sha256:{}", "A".repeat(64)),
        format!("SHA256:{digits}"),
        format!("sha512:{digits}"),
        format!("sha256:{short}g"),
        format!("sha256:{short} "),
        format!("sha256:{short}/"),
        format!("sha256:{short}:"),
        format!("sha256:{short}`"),
        format!("sha256{digits}"),
        format!(" sha256:{digits}"),
        format!("sha256:{digits}\n"),
        format!("sha256:{digits} "),
        format!("sha256:{}é", "a".repeat(62)),
    ]
}

/// A text of the form is a digest, kept as it was written, and written back by `Display` and as JSON as it was read.
///
/// Scenario: `sha256:` and 64 digits that hold each hexadecimal digit is read.
///
/// Expected behavior:
/// - it is a digest whose text is the one read;
/// - `Display` writes that text, and so does JSON, as a string.
#[test]
fn a_text_of_the_form_is_a_digest_written_back_as_it_was_read() {
    let digest = written().parse::<Digest>();
    assert_eq!(digest.as_ref().map(Digest::as_str), Ok(written().as_str()));
    assert_eq!(digest.as_ref().map(ToString::to_string), Ok(written()));
    assert_eq!(
        digest.map(|digest| serde_json::to_value(digest).ok()),
        Ok(Some(json!(written())))
    );
}

/// A text of any other form is refused.
///
/// Scenario: each text of `refused` is read.
///
/// Expected behavior:
/// - each is refused as no digest.
#[test]
fn a_text_of_another_form_is_refused() {
    for text in refused() {
        assert_eq!(text.parse::<Digest>(), Err(NotADigest), "{text:?}");
    }
}

/// JSON is read through the same reader: a string of the form is a digest, and any other value is refused.
///
/// Scenario: the text of the form, each text of `refused`, a number and null are read from JSON.
///
/// Expected behavior:
/// - the text of the form is read as the digest that it writes;
/// - every other value is refused.
#[test]
fn a_digest_is_read_from_json_through_the_same_reader() {
    let read = |value: Value| serde_json::from_value::<Digest>(value).ok();
    assert_eq!(
        read(json!(written())).as_ref().map(Digest::as_str),
        Some(written().as_str())
    );
    for value in (refused().map(Value::String).into_iter()).chain([json!(5), Value::Null]) {
        assert_eq!(read(value.clone()), None, "{value}");
    }
}

/// The schema states the form that the reader reads, by its pattern and its length, which closes what `$` leaves open in an engine where `$` matches before a last line feed.
///
/// Scenario: the schema of a digest is generated.
///
/// Expected behavior:
/// - it is a string whose pattern is `sha256:` and 64 lower-case hexadecimal digits, the whole text;
/// - its length is 71 characters, no fewer and no more.
#[test]
fn the_schema_states_the_form_by_its_pattern() {
    let schema = serde_json::to_value(schemars::schema_for!(Digest)).ok();
    let stated = schema.as_ref().map(|schema| {
        (
            schema.get("type"),
            schema.get("pattern"),
            schema.get("minLength"),
            schema.get("maxLength"),
        )
    });
    assert_eq!(
        stated,
        Some((
            Some(&json!("string")),
            Some(&json!("^sha256:[0-9a-f]{64}$")),
            Some(&json!(71)),
            Some(&json!(71))
        ))
    );
}

/// A digest made from the bytes of a hash is written in the form, and read back by the reader as itself.
///
/// Scenario: digests are made from 32 bytes of 0, of 255, and of 0 to 31 in turn.
///
/// Expected behavior:
/// - each writes `sha256:` and two lower-case hexadecimal digits for each byte, in order;
/// - the reader reads each text back as the digest that wrote it.
#[test]
fn a_digest_made_from_a_hash_is_read_back_as_itself() {
    let counted: [u8; 32] = std::array::from_fn(|index| u8::try_from(index).unwrap_or(u8::MAX));
    let cases = [
        ([0; 32], format!("sha256:{}", "00".repeat(32))),
        ([255; 32], format!("sha256:{}", "ff".repeat(32))),
        (
            counted,
            "sha256:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f".to_owned(),
        ),
    ];
    for (hash, written) in cases {
        let digest = Digest::from_sha256(hash);
        assert_eq!(digest.as_str(), written);
        assert_eq!(digest.as_str().parse::<Digest>(), Ok(digest.clone()));
    }
}
