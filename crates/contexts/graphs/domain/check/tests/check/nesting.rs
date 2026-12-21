// SPDX-License-Identifier: Apache-2.0
//! A file nests at most 256 levels, judged before anything of it is parsed (bounds §1), and the parser's own bound of 512 is never what refuses one.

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

/// Returns the sentence of a file that nests past the bound.
fn too_deep() -> String {
    format!("The file nests deeper than {MOST_NESTING} levels, the most that a file may.")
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
/// - one finding, at the whole file, at the line and column of the 257th opening bracket, which says that the file nests deeper than 256 levels.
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
