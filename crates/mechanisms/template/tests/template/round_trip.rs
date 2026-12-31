// SPDX-License-Identifier: Apache-2.0
//! A text made from parts is taken apart into them.

use kinegraph_template::{Part, parts};
use proptest::collection::vec;
use proptest::option;
use proptest::prop_assert_eq;
use proptest::strategy::Strategy;
use proptest::test_runner::TestRunner;

/// Returns the texts of a template: one character or more, in which each `{` stands before another character, so that none holds `{{` or ends in the `{` that would open the slot after it early.
fn texts() -> impl Strategy<Value = String> {
    "(?s)([^{]|\\{[^{]){1,6}"
}

/// Returns slots, each as its text and the white space on its two sides: a text with none around it and no `}}` in it, which may be empty, and one space at least after it, so that a text that ends in `}` does not close the slot early.
fn slots() -> impl Strategy<Value = (String, String, String)> {
    let text = "(?s)([^}]|\\}[^}]){0,6}".prop_map(|text| text.trim().to_owned());
    (text, "[ \t\n]{0,2}", "[ \t\n]{1,2}")
}

/// A text made from parts is taken apart into them, whatever the texts and the slots hold.
///
/// Scenario: 256 generated texts, each made from up to five slots, each with a text before it or none, and a text at the end or none.
///
/// Expected behavior:
/// - each is taken apart into the parts that it was made from, a slot by its text alone;
/// - one made from no slot is given as none.
#[test]
fn a_text_made_from_parts_is_taken_apart_into_them() {
    let made = (
        vec((option::of(texts()), slots()), 0..6),
        option::of(texts()),
    );
    TestRunner::default()
        .run(&made, |(slotted, last)| {
            let mut written = String::new();
            let mut made = Vec::new();
            for (before, (slot, left, right)) in &slotted {
                if let Some(before) = before {
                    written.push_str(before);
                    made.push(Part::Text(before.clone()));
                }
                written.extend(["{{", left, slot, right, "}}"]);
                made.push(Part::Slot(slot.as_str()));
            }
            if let Some(last) = &last {
                written.push_str(last);
                made.push(Part::Text(last.clone()));
            }
            let expected = (!slotted.is_empty()).then_some(made);
            prop_assert_eq!(parts(&written), Ok(expected));
            Ok(())
        })
        .unwrap();
}
