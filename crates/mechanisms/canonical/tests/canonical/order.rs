// SPDX-License-Identifier: Apache-2.0
//! An object's keys are written in the order of their UTF-16 code units, at every depth.

use crate::written::written;

/// The keys of RFC 8785 §3.2.3's sample stand in the order that the section gives.
///
/// Scenario: an object of seven keys, a control character, a digit and characters inside and outside the basic plane, written escaped, is written.
///
/// Expected behavior:
/// - the keys stand as the section orders their values: carriage return, one, the control, ö, the euro sign, the emoji, then the Hebrew letter.
#[test]
fn the_keys_of_the_rfc_s_sample_stand_in_its_order() {
    let text = r#"{
        "\u20ac": "Euro Sign",
        "\r": "Carriage Return",
        "\ufb33": "Hebrew Letter Dalet With Dagesh",
        "1": "One",
        "\ud83d\ude00": "Emoji: Grinning Face",
        "\u0080": "Control",
        "\u00f6": "Latin Small Letter O With Diaeresis"
    }"#;
    let expected = concat!(
        r#"{"\r":"Carriage Return","1":"One","#,
        "\"\u{80}\":\"Control\",",
        "\"\u{f6}\":\"Latin Small Letter O With Diaeresis\",",
        "\"\u{20ac}\":\"Euro Sign\",",
        "\"\u{1f600}\":\"Emoji: Grinning Face\",",
        "\"\u{fb33}\":\"Hebrew Letter Dalet With Dagesh\"}",
    );
    assert_eq!(written(text), expected);
}

/// A key outside the basic plane stands before one inside it that has a greater code point, since its first UTF-16 code unit is the lesser.
///
/// Scenario: an object whose keys are U+FB33, U+1F600 and U+E000, in that order, is written.
///
/// Expected behavior:
/// - the keys stand as U+1F600, U+E000, U+FB33, where the order of code points would put U+1F600 last.
#[test]
fn keys_are_ordered_by_utf_16_code_units_and_not_by_code_points() {
    let text = r#"{"\ufb33": 1, "\ud83d\ude00": 2, "\ue000": 3}"#;
    assert_eq!(
        written(text),
        "{\"\u{1f600}\":2,\"\u{e000}\":3,\"\u{fb33}\":1}"
    );
}

/// The keys of an object inside a list, and of one inside an object, are ordered too, and the list keeps its order.
///
/// Scenario: a list of a number and an object, whose keys are out of order and one of which holds another such object, is written.
///
/// Expected behavior:
/// - the list's items stand as they were;
/// - each object's keys stand in order: the empty key first, then by code unit, `"10"` before `"d"` and `"A"` before `"a"`.
#[test]
fn keys_are_ordered_at_every_depth_and_a_list_keeps_its_order() {
    let text = r#"[56, {"d": true, "10": null, "": {"a": [], "A": 0}, "1": []}]"#;
    assert_eq!(
        written(text),
        r#"[56,{"":{"A":0,"a":[]},"1":[],"10":null,"d":true}]"#
    );
}
