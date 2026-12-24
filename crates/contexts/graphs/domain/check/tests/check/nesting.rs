// SPDX-License-Identifier: Apache-2.0
//! A file nests at most 256 levels (bounds §1), and the parser's own bound of 512 never decides.

use graphs::Rule;
use kinegraph_check::parse;
use nesting::DEEPEST;

use crate::parsing::{finding, refused};

/// Returns the opening of lists and objects, alternately, nested `depth` levels and never closed. Each object but the innermost holds the next level under the key `k`, and the innermost holds nothing.
fn opened(depth: usize) -> String {
    let mut text = String::new();
    for level in 0..depth {
        text.push_str(match (level % 2, level + 1 == depth) {
            (0, _) => "[",
            (_, true) => "{",
            (_, false) => "{\"k\":",
        });
    }
    text
}

/// Returns lists and objects, alternately, nested `depth` levels, each closed.
fn nested(depth: usize) -> String {
    let mut text = opened(depth);
    for level in (0..depth).rev() {
        text.push(if level % 2 == 0 { ']' } else { '}' });
    }
    text
}

/// Returns objects nested `depth` levels, each holding the next under the key `k`, and the innermost the number 1.
fn members(depth: usize) -> String {
    format!("{}1{}", "{\"k\":".repeat(depth), "}".repeat(depth))
}

/// Returns the sentence of a file that nests past the bound.
fn too_deep() -> String {
    format!(
        "The file opens more than {DEEPEST} brackets and braces outside its texts in double quotes before it closes them, and a file nests {DEEPEST} levels at most."
    )
}

/// A file that nests as deep as the bound is parsed.
///
/// Scenario: lists and objects, alternately, nested 256 levels, the innermost empty, are parsed.
///
/// Expected behavior:
/// - the bound is 256;
/// - the text is parsed.
#[test]
fn a_file_nested_as_deep_as_the_bound_is_parsed() {
    assert_eq!(DEEPEST, 256);
    assert!(parse(&nested(256), None).is_ok());
}

/// A file that nests one level past the bound is refused at the bracket that opens that level.
///
/// Scenario: lists and objects, alternately, nested 257 levels, are parsed.
///
/// Expected behavior:
/// - one finding, at the whole file, at the line and column of the 257th opening bracket, which says that the file opens more than 256 brackets and braces before it closes them.
#[test]
fn a_file_nested_one_level_past_the_bound_is_refused_where_that_level_opens() {
    let text = nested(257);
    let column = opened(257).chars().count();
    assert_eq!(
        refused(&text),
        [finding("", 1, column, Rule::OutOfBounds, &too_deep())]
    );
}

/// A file nested past the parser's own bound of 512, and never closed, is refused as one nested one level past 256 is.
///
/// Scenario: lists and objects, alternately, nested 600 levels and never closed, are parsed.
///
/// Expected behavior:
/// - the one finding is that of a file one level past 256, at the 257th opening bracket, and not the parser's.
#[test]
fn a_file_nested_past_the_parser_s_own_bound_is_refused_alike() {
    let column = opened(257).chars().count();
    assert_eq!(
        refused(&opened(600)),
        [finding("", 1, column, Rule::OutOfBounds, &too_deep())]
    );
}

/// A file nested far past the parser's own bound is refused where its 257th level opens, and the parser, which meets the text too, stops at its own bound and holds the stack no deeper.
///
/// Scenario: lists nested 100,000 levels, and objects nested 100,000 levels, each holding the next under the key `k`, are parsed.
///
/// Expected behavior:
/// - one finding each, at the whole file, at the 257th opening bracket or brace, which says that the file opens more than 256 before it closes them;
/// - the test's own thread, with its stack of the default size, runs to its end.
#[test]
fn a_file_nested_far_past_the_parser_s_own_bound_is_refused_where_level_257_opens() {
    let lists = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
    assert_eq!(
        refused(&lists),
        [finding("", 1, 257, Rule::OutOfBounds, &too_deep())]
    );
    let column = "{\"k\":".len() * 256 + 1;
    assert_eq!(
        refused(&members(100_000)),
        [finding("", 1, column, Rule::OutOfBounds, &too_deep())]
    );
}

/// A file of objects nested as deep as the bound, each a member of the one above, is parsed: the parser's own bound, with no room to spare here, is never what refuses a file.
///
/// Scenario: objects nested 256 levels, each holding the next under the key `k` and the innermost the number 1, are parsed. The parser holds a range for each object and each member, 512 in all, when it reaches the 1, and refuses only more than 512.
///
/// Expected behavior:
/// - the text is parsed.
#[test]
fn a_file_of_members_nested_as_deep_as_the_bound_is_parsed() {
    assert!(parse(&members(256), None).is_ok());
}

/// Of a character that JSON does not take and a level past the bound, the one written first is the finding, as the two are judged in two passes.
///
/// Scenario: a form feed before lists and objects, alternately, opened 300 levels; and the same 300 levels with a form feed after them.
///
/// Expected behavior:
/// - the first is refused at the form feed, column 1, as a control character outside a text;
/// - the second is refused at the 257th opening bracket, as a file nested past the bound.
#[test]
fn of_a_character_and_a_level_past_the_bound_the_first_written_is_found() {
    let feed = "The file is not JSON: U+000C, a control character, stands outside its texts in double quotes, where JSON's only white space is the space, the tab, the line feed and the carriage return.";
    let before = format!("\u{c}{}", opened(300));
    assert_eq!(refused(&before), [finding("", 1, 1, Rule::NotJson, feed)]);
    let after = format!("{}\u{c}", opened(300));
    let column = opened(257).chars().count();
    assert_eq!(
        refused(&after),
        [finding("", 1, column, Rule::OutOfBounds, &too_deep())]
    );
}

/// Of a fault that the parser refuses and a level past the bound, the one written first is the finding, as the depth is judged apart from the parser.
///
/// Scenario: a list whose items miss a comma, a list whose item is a bare word, and a comment, each before lists and objects, alternately, opened 300 levels; and the same 300 levels with a comment after them.
///
/// Expected behavior:
/// - the first three are refused where the parser stopped, in its sentence: after the first item, where its comma belongs, at column 3; at the word, column 2; at the comment, column 1;
/// - the last is refused at the 257th opening bracket, as a file nested past the bound.
#[test]
fn of_a_fault_of_the_parser_and_a_level_past_the_bound_the_first_written_is_found() {
    let comma = "The file is not JSON: a value follows an item or a member with no comma between them, as the digits after a number's leading 0 do.";
    let word = "The file is not JSON: it writes what JSON does not, such as a word but true, false and null.";
    let comment = "The file is not JSON: it holds a comment, and JSON has none.";
    let levels = opened(300);
    for (before, column, message) in [
        ("[1 2, ", 3, comma),
        ("[a, ", 2, word),
        ("// c\n", 1, comment),
    ] {
        let text = format!("{before}{levels}");
        assert_eq!(
            refused(&text),
            [finding("", 1, column, Rule::NotJson, message)],
            "{before:?}"
        );
    }
    let column = opened(257).chars().count();
    assert_eq!(
        refused(&format!("{levels}// c")),
        [finding("", 1, column, Rule::OutOfBounds, &too_deep())]
    );
}
