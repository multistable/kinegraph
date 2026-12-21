// SPDX-License-Identifier: Apache-2.0
//! A list's form is made of its items' forms, and a text's and a whole number's forms are those that `canonical` writes.

use json_strategies::values;
use kinegraph_canonical::{canonical, list, text, whole};
use proptest::collection::vec;
use proptest::prelude::any;
use proptest::prop_assert_eq;
use proptest::test_runner::TestRunner;
use serde_json::Value;

/// Returns the canonical form of `value` as text.
fn form(value: &Value) -> String {
    String::from_utf8(canonical(value).unwrap()).unwrap()
}

/// The form of a list made from its items' forms is the canonical form of the list.
///
/// Scenario: 256 generated lists of up to five values, each value of any form that `json_strategies::values` gives (a list, the empty one among them, at any depth below the top), are written as the list of their items' canonical forms, and as the list itself.
///
/// Expected behavior:
/// - the two are the same text;
/// - the list of no items is `[]`.
#[test]
fn a_list_s_form_is_made_of_its_items_forms() {
    TestRunner::default()
        .run(&vec(values(), 0..6), |items| {
            let forms: Vec<String> = items.iter().map(form).collect();
            prop_assert_eq!(
                list(forms.iter().map(String::as_str)),
                form(&Value::Array(items))
            );
            Ok(())
        })
        .unwrap();
    assert_eq!(list([]), "[]");
}

/// A text's form is the form that `canonical` writes of the text as a value.
///
/// Scenario: 256 generated texts of any characters, a text of a quote, a backslash, U+0001 and U+1F600, and a text of every control below U+0020, `/`, U+007F, U+2028 and U+2029 are written.
///
/// Expected behavior:
/// - each is written as `canonical` writes it;
/// - the quote and the backslash are escaped, U+0001 is written `\u0001`, and U+1F600 as it is;
/// - the text of every control, `/`, U+007F, U+2028 and U+2029 is written as `canonical` writes it as a value.
#[test]
fn a_text_s_form_is_the_form_of_the_text_as_a_value() {
    TestRunner::default()
        .run(&"(?s).{0,12}", |written| {
            prop_assert_eq!(text(&written), form(&Value::from(written.as_str())));
            Ok(())
        })
        .unwrap();
    assert_eq!(text("\"\\\u{1}\u{1f600}"), "\"\\\"\\\\\\u0001\u{1f600}\"");
    let every: String = (0..0x20_u32)
        .filter_map(char::from_u32)
        .chain(['/', '\u{7f}', '\u{2028}', '\u{2029}'])
        .collect();
    assert_eq!(text(&every), form(&Value::from(every.as_str())));
}

/// A whole number's form is its decimal digits, as `canonical` writes it.
///
/// Scenario: 256 generated numbers of 32 bits, and 0 and the greatest, are written.
///
/// Expected behavior:
/// - each is written as `canonical` writes it;
/// - 0 is `0` and the greatest is `4294967295`.
#[test]
fn a_whole_number_s_form_is_its_digits() {
    TestRunner::default()
        .run(&any::<u32>(), |number| {
            prop_assert_eq!(whole(number), form(&Value::from(number)));
            Ok(())
        })
        .unwrap();
    assert_eq!(
        (whole(0), whole(u32::MAX)),
        ("0".to_owned(), "4294967295".to_owned())
    );
}
