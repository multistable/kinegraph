// SPDX-License-Identifier: Apache-2.0
//! A space's name, read from a text.

use kinegraph_access::{NotASpace, Space};

use crate::space_texts::{ADMITTED, REFUSED};

/// A text of the page's form is a space's name, kept as it was written.
///
/// Scenario: each admitted text of `space_texts.rs` is read, the longest of 63 characters among them.
///
/// Expected behavior:
/// - each is a space whose name is the text.
#[test]
fn a_text_of_the_form_is_a_space() {
    assert_eq!(ADMITTED.map(str::len).iter().max(), Some(&Space::LONGEST));

    for text in ADMITTED {
        assert_eq!(
            text.parse::<Space>().map(|space| space.as_str().to_owned()),
            Ok(text.to_owned())
        );
    }
}

/// A text of any other form is refused.
///
/// Scenario: each refused text of `space_texts.rs` is read: an empty text, a separator at the start, at the end and after another, a capital, a space, a dot, a letter with an accent, and a name of 64 characters.
///
/// Expected behavior:
/// - each is refused as no space's name.
#[test]
fn a_text_of_another_form_is_refused() {
    assert_eq!(
        REFUSED.map(str::len).iter().max(),
        Some(&(Space::LONGEST + 1))
    );

    for text in REFUSED {
        assert_eq!(text.parse::<Space>(), Err(NotASpace), "{text:?}");
    }
}
