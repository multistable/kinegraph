// SPDX-License-Identifier: Apache-2.0
//! How deep bytes nest: the bracket or the brace that opens the first level past the bound, levels closed by either, what stands inside a text in double quotes, and bytes nested far past any bound; how a JSON text is read within the bound (`read.rs`); what bytes open as (`opens.rs`); and the first key that a JSON text names twice in one object (`twice.rs`).

mod opens;
mod read;
mod twice;

use kinegraph_nesting::past;

/// Returns lists and objects, alternately, opened `depth` levels and never closed, each object holding the next level under the key `k`.
fn opened(depth: usize) -> String {
    (0..depth)
        .map(|level| if level % 2 == 0 { "[" } else { "{\"k\":" })
        .collect()
}

/// Returns the offset of the bracket or the brace that opens level `level`, counted from 1, in what [`opened`] gives.
fn opening(level: usize) -> usize {
    opened(level - 1).len()
}

/// Bytes that nest as deep as the bound are taken, and those one level deeper are found at the bracket or the brace that opens that level.
///
/// Scenario: lists and objects, alternately, opened 4 and 5 levels, under a bound of 4; one list, and one object, under a bound of 0; and an empty text under a bound of 0.
///
/// Expected behavior:
/// - 4 levels are taken, and 5 are found at the fifth opening, a list's;
/// - under a bound of 0, a list and an object are each found at their first byte, and the empty text is taken.
#[test]
fn a_level_past_the_bound_is_found_where_it_opens() {
    assert_eq!(past(opened(4).as_bytes(), 4), None);
    assert_eq!(past(opened(5).as_bytes(), 4), Some(opening(5)));
    assert_eq!(past(opened(6).as_bytes(), 4), Some(opening(5)));
    assert_eq!(past(b"[]", 0), Some(0));
    assert_eq!(past(b"{}", 0), Some(0));
    assert_eq!(past(b"", 0), None);
}

/// A level that is closed is counted no more, by a closing bracket or a closing brace, and a closing that closes nothing is counted as nothing.
///
/// Scenario: under a bound of 2, a list of 300 empty lists, and a list of 300 empty objects, each side by side; and, under a bound of 1, three closing brackets before two opening ones.
///
/// Expected behavior:
/// - each list is taken, though it opens 301 brackets and braces;
/// - after the three closings, the second opening is found past the bound of 1.
#[test]
fn a_closed_level_is_counted_no_more() {
    let lists = format!("[{}]", vec!["[]"; 300].join(","));
    let objects = format!("[{}]", vec!["{}"; 300].join(","));
    assert_eq!(past(lists.as_bytes(), 2), None);
    assert_eq!(past(objects.as_bytes(), 2), None);
    assert_eq!(past(b"]]][[", 1), Some(4));
}

/// A bracket or a brace inside a text in double quotes opens nothing, nor does one after an escaped quote inside a text; a quote after an escaped backslash ends the text.
///
/// Scenario: under a bound of 1, a list that holds the text `"[[[{{{"`; one that holds a text with an escaped quote and then `[{`; and one that holds a text that ends in an escaped backslash, followed by a list.
///
/// Expected behavior:
/// - the first two are taken;
/// - in the third, the list after the text is found past the bound.
#[test]
fn what_stands_inside_a_text_opens_nothing() {
    assert_eq!(past(br#"["[[[{{{"]"#, 1), None);
    assert_eq!(past(br#"["\"[{"]"#, 1), None);
    let ended = br#"["a\\", []]"#;
    assert_eq!(past(ended, 1), Some(8));
}

/// Bytes nested far past the bound are found where the first level past it opens, in one pass that holds no stack.
///
/// Scenario: lists nested 100,000 levels, and objects nested 100,000 levels, each holding the next under the key `k`, under a bound of 256.
///
/// Expected behavior:
/// - each is found at the opening of level 257.
#[test]
fn bytes_nested_far_past_the_bound_are_found_where_the_first_level_past_it_opens() {
    let lists = "[".repeat(100_000);
    assert_eq!(past(lists.as_bytes(), 256), Some(256));
    let objects = "{\"k\":".repeat(100_000);
    assert_eq!(past(objects.as_bytes(), 256), Some(256 * "{\"k\":".len()));
}
