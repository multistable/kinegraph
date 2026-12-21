// SPDX-License-Identifier: Apache-2.0
//! The check finds a text to be JSON exactly where `serde_json`'s reader does, but for a key named twice.

use kinegraph_check::parse;
use proptest::prelude::{Just, Strategy, any, prop_oneof};
use proptest::prop_assert;
use proptest::sample::{Index, select};
use proptest::test_runner::TestRunner;
use serde_json::Value;

use crate::values::values;

/// How one character changes a text.
#[derive(Debug, Clone, Copy)]
enum Change {
    /// Put before the character at its place, or at the end.
    Inserted,
    /// Put in the stead of the character at its place.
    Replaced,
}

/// Returns the characters that a change puts in a text: every control character, each kind of white space, and the marks, digits, signs and letters that JSON writes.
fn characters() -> impl Strategy<Value = char> {
    let mut characters: Vec<char> = (0..0x20).filter_map(char::from_u32).collect();
    characters.extend([
        ' ', '\u{7f}', '\u{85}', '\u{a0}', '\u{1680}', '\u{2000}', '\u{2028}', '\u{2029}',
        '\u{3000}', '\u{feff}', '"', '\\', '/', '[', ']', '{', '}', ',', ':', '0', '1', '9', '-',
        '+', '.', 'e', 'E', 'u',
    ]);
    select(characters)
}

/// Returns `text` with `character` put at the place that `at` chooses, as `change` says.
fn changed(text: &str, at: Index, character: char, change: Change) -> String {
    let mut characters: Vec<char> = text.chars().collect();
    match change {
        Change::Inserted => {
            let place = at.index(characters.len() + 1);
            characters.insert(place, character);
        }
        Change::Replaced => {
            let place = at.index(characters.len());
            characters[place] = character;
        }
    }
    characters.into_iter().collect()
}

/// The check finds a text to be JSON exactly where `serde_json`'s reader does, but where an object names a key twice: `serde_json` keeps the last, and the check refuses the text. A number that no double holds is refused on each side: `serde_json` says that it is out of range, and the check has a finding of it.
///
/// Scenario: 256 generated values are each written by `serde_json`, compact or pretty, and one character is inserted into the text or put in the stead of one of its characters: a control character, a kind of white space, a quote, a backslash, a slash, a bracket, a brace, a comma, a colon, a digit, a sign, a point, an exponent's letter or a `u`.
///
/// Expected behavior:
/// - where `serde_json` reads the text, the check parses it, or finds in it only keys named twice;
/// - where `serde_json` does not, the check refuses it.
#[test]
fn the_check_finds_a_text_json_where_serde_json_does() {
    let changes = prop_oneof![Just(Change::Inserted), Just(Change::Replaced)];
    let cases = (
        values(),
        any::<bool>(),
        any::<Index>(),
        characters(),
        changes,
    );
    TestRunner::default()
        .run(&cases, |(value, pretty, at, character, change)| {
            let written = if pretty {
                serde_json::to_string_pretty(&value)
            } else {
                serde_json::to_string(&value)
            };
            let text = changed(&written.unwrap(), at, character, change);
            let read = serde_json::from_str::<Value>(&text).is_ok();
            match parse(&text, None) {
                Ok(_) => prop_assert!(read, "the check parses what serde_json does not: {text:?}"),
                Err(findings) => {
                    let twice = findings
                        .iter()
                        .all(|finding| finding.message.contains("is named a second time"));
                    prop_assert!(!read || twice, "{text:?}: {findings:?}");
                }
            }
            Ok(())
        })
        .unwrap();
}
