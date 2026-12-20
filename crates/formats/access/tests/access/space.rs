// SPDX-License-Identifier: Apache-2.0
//! A space's name, read from a text.

use kinegraph_access::{NotASpace, Space};

/// A text of the page's form is a space's name, kept as it was written.
///
/// Scenario: one letter, one digit, groups joined by a hyphen and by an underscore, and a name of 63 characters are read.
///
/// Expected behavior:
/// - each is a space whose name is the text.
#[test]
fn a_text_of_the_form_is_a_space() {
    let longest = format!("a{}", "-b".repeat(31));
    assert_eq!(longest.len(), Space::LONGEST);

    for text in ["a", "7", "team-a", "a_b-c9", longest.as_str()] {
        assert_eq!(
            text.parse::<Space>().map(|space| space.as_str().to_owned()),
            Ok(text.to_owned())
        );
    }
}

/// A text of any other form is refused.
///
/// Scenario: an empty text, a separator at the start, at the end and after another, a capital, a space, a dot, a letter with an accent, and a name of 64 characters are read.
///
/// Expected behavior:
/// - each is refused as no space's name.
#[test]
fn a_text_of_another_form_is_refused() {
    let too_long = "a".repeat(Space::LONGEST + 1);

    for text in [
        "",
        "-a",
        "a-",
        "_a",
        "a--b",
        "a-_b",
        "Team",
        "a b",
        "a.b",
        "é",
        too_long.as_str(),
    ] {
        assert_eq!(text.parse::<Space>(), Err(NotASpace), "{text:?}");
    }
}
