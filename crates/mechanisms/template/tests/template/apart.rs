// SPDX-License-Identifier: Apache-2.0
//! What a text is taken apart into, text by text, and the text that opens a slot and never closes it.

use kinegraph_template::{Part, Unclosed, parts};

/// Returns a part that is the text `text`.
fn text(text: &str) -> Part<&str> {
    Part::Text(text.to_owned())
}

/// A text is taken apart into its texts and its slots, in their order: every `{{` opens a slot, the first `}}` after it closes it, a slot's text has no white space around it, and no text is empty.
///
/// Scenario: a text with no slot, the empty text, and a `}}` and a `{` that open none; a slot alone, one between two texts and one with no space in it; three slots among texts, and two that touch; slots with a line feed and a tab around their texts, and a space inside; a `}}` before a slot and after one; `{{{` and `}}}`; a `{{` inside a slot; and a slot of nothing, with a space and with none.
///
/// Expected behavior:
/// - the four with no `{{` have no slot, and are given as none;
/// - each other is the parts written beside it: a text as it stands, and a slot without the white space around it, the one of nothing with an empty text;
/// - no empty text stands before, between or after the slots.
#[test]
fn a_text_is_taken_apart_into_its_texts_and_its_slots() {
    let slot = Part::Slot;
    let table = [
        ("", None),
        ("Hello!", None),
        ("a }} b", None),
        ("{ a } {", None),
        ("{{ a }}", Some(vec![slot("a")])),
        (
            "Hello, {{ a.b }}!",
            Some(vec![text("Hello, "), slot("a.b"), text("!")]),
        ),
        ("x{{a}}", Some(vec![text("x"), slot("a")])),
        (
            "{{ a }} of {{ b }}, {{ c }}.",
            Some(vec![
                slot("a"),
                text(" of "),
                slot("b"),
                text(", "),
                slot("c"),
                text("."),
            ]),
        ),
        ("{{ a }}{{ b }}", Some(vec![slot("a"), slot("b")])),
        ("{{\n\ta + b }} ", Some(vec![slot("a + b"), text(" ")])),
        ("}}{{ a }}}}", Some(vec![text("}}"), slot("a"), text("}}")])),
        ("{{{ a }}}", Some(vec![slot("{ a"), text("}")])),
        ("{{ a {{ b }}", Some(vec![slot("a {{ b")])),
        ("{{}}", Some(vec![slot("")])),
        ("a{{ }}", Some(vec![text("a"), slot("")])),
    ];
    for (written, apart) in table {
        assert_eq!(parts(written), Ok(apart), "{written}");
    }
}

/// A text that opens a slot and never closes it is refused, at the slot that it does not close.
///
/// Scenario: a text that is `{{` alone; one whose slot is closed by a single `}`; one whose slot stands after characters of more bytes than one; and one whose first slot is closed and whose second is not.
///
/// Expected behavior:
/// - each is refused, with how many code points stand before the `{{` that opens the slot: 0, 0, 3 and 8.
#[test]
fn a_slot_that_is_never_closed_is_refused_where_it_opens() {
    for (written, at) in [
        ("{{", 0),
        ("{{ a }", 0),
        ("é€ {{ a", 3),
        ("{{ a }} {{ b", 8),
    ] {
        assert_eq!(parts(written), Err(Unclosed { at }), "{written}");
    }
}
