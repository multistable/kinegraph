// SPDX-License-Identifier: Apache-2.0
//! RFC 8785's own samples, each written as the section that gives it says.

use kinegraph_canonical::canonical;
use serde_json::Value;

use crate::written::written;

/// The sample of RFC 8785 §3.2.2 is written as the bytes of its §3.2.4.
///
/// Scenario: the value of §3.2.2, with its numbers, its escaped text and its literals, is written.
///
/// Expected behavior:
/// - the bytes are those that §3.2.4 gives, byte for byte.
#[test]
fn the_sample_of_the_rfc_is_written_as_its_bytes() {
    let text = r#"{
        "numbers": [333333333.33333329, 1E30, 4.50, 2e-3, 0.000000000000000000000000001],
        "string": "\u20ac$\u000F\u000aA'\u0042\u0022\u005c\\\"\/",
        "literals": [null, true, false]
    }"#;
    let bytes: Vec<u8> = "7b 22 6c 69 74 65 72 61 6c 73 22 3a 5b 6e 75 6c 6c 2c 74 72
        75 65 2c 66 61 6c 73 65 5d 2c 22 6e 75 6d 62 65 72 73 22 3a
        5b 33 33 33 33 33 33 33 33 33 2e 33 33 33 33 33 33 33 2c 31
        65 2b 33 30 2c 34 2e 35 2c 30 2e 30 30 32 2c 31 65 2d 32 37
        5d 2c 22 73 74 72 69 6e 67 22 3a 22 e2 82 ac 24 5c 75 30 30
        30 66 5c 6e 41 27 42 5c 22 5c 5c 5c 5c 5c 22 2f 22 7d"
        .split_whitespace()
        .map(|pair| u8::from_str_radix(pair, 16).unwrap())
        .collect();
    let value: Value = serde_json::from_str(text).unwrap();
    assert_eq!(canonical(&value).unwrap(), bytes);
}

/// The record of RFC 8785's appendix C is written with its keys in order.
///
/// Scenario: an object of five texts, its keys in no order, is written.
///
/// Expected behavior:
/// - the keys stand in the order that the appendix gives, with no space.
#[test]
fn the_record_of_appendix_c_is_written_with_its_keys_in_order() {
    let text = r#"{"name": "John Doe", "address": "2000 Sunset Boulevard",
        "city": "Los Angeles", "zip": "90001", "state": "CA"}"#;
    assert_eq!(
        written(text),
        r#"{"address":"2000 Sunset Boulevard","city":"Los Angeles","name":"John Doe","state":"CA","zip":"90001"}"#,
    );
}

/// The texts of RFC 8785's appendix E stay texts, as they are written.
///
/// Scenario: an object of a time and a number, each written as a text, and of a number, is written.
///
/// Expected behavior:
/// - each text is written as it was, `"055"` among them, and the number as `3.5`.
#[test]
fn the_texts_of_appendix_e_are_written_as_they_are() {
    let text = r#"{"time": "2019-01-28T07:45:10Z", "big": "055", "val": 3.5}"#;
    assert_eq!(
        written(text),
        r#"{"big":"055","time":"2019-01-28T07:45:10Z","val":3.5}"#
    );
}
