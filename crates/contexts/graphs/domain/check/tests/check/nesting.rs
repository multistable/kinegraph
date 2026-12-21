// SPDX-License-Identifier: Apache-2.0
//! A file nests at most 256 levels (bounds §1), and the parser's own bound of 512 never decides.

use kinegraph_check::{MOST_NESTING, parse};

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
        "The file opens more than {MOST_NESTING} brackets and braces outside its texts in double quotes before it closes them, and a file nests {MOST_NESTING} levels at most."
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
    assert_eq!(MOST_NESTING, 256);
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
    assert_eq!(refused(&text), [finding("", 1, column, &too_deep())]);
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
    assert_eq!(refused(&opened(600)), [finding("", 1, column, &too_deep())]);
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
    assert_eq!(refused(&lists), [finding("", 1, 257, &too_deep())]);
    let column = "{\"k\":".len() * 256 + 1;
    assert_eq!(
        refused(&members(100_000)),
        [finding("", 1, column, &too_deep())]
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

/// A level that is closed is counted no more, by a closing bracket or a closing brace: a list of many empty lists, or of many empty objects, nests 2 deep.
///
/// Scenario: a list of 300 empty lists, and a list of 300 empty objects, each side by side, are parsed.
///
/// Expected behavior:
/// - each text is parsed, though it opens 301 brackets and braces.
#[test]
fn a_closed_level_is_counted_no_more() {
    for empty in ["[]", "{}"] {
        let text = format!("[{}]", vec![empty; 300].join(","));
        assert!(parse(&text, None).is_ok(), "{empty}");
    }
}

/// A bracket inside a text opens no level, nor does one after an escaped quote inside a text.
///
/// Scenario: lists nested 256 levels, the innermost holding the texts `"[[[{{{"` and `"\"[{"`, are parsed.
///
/// Expected behavior:
/// - the text is parsed.
#[test]
fn a_bracket_inside_a_text_opens_no_level() {
    let text = format!(
        "{}\"[[[{{{{{{\", \"\\\"[{{\"{}",
        "[".repeat(256),
        "]".repeat(256)
    );
    assert!(parse(&text, None).is_ok(), "{text}");
}
