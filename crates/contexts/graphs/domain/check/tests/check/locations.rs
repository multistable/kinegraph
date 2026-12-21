// SPDX-License-Identifier: Apache-2.0
//! Where a file writes a value: the line and the column, each from 1, the column in code points (types §3), a line ending at a line feed, at a carriage return and a line feed, or at a carriage return alone.

use kinegraph_check::{Location, Pointer, parse};

use crate::parsing::{FILE, finding, pointer, refused};

/// A column counts code points, however many bytes each takes.
///
/// Scenario: an object whose key is `é` and an emoji, of two and four bytes, holds a number that no double holds.
///
/// Expected behavior:
/// - the finding's column is 7: the brace, the quote, the two characters, the quote and the colon stand before it.
#[test]
fn a_column_counts_code_points() {
    let text = "{\"\u{e9}\u{1f600}\":1e999}";
    let message = "The number 1e999 is too large for any double to hold.";
    assert_eq!(refused(text), [finding("/\u{e9}\u{1f600}", 1, 7, message)]);
}

/// A line ends at a line feed, at a carriage return and the line feed after it, and at a carriage return alone.
///
/// Scenario: a list whose items stand after a carriage return and a line feed, a line feed, and a carriage return alone, the last a number that no double holds.
///
/// Expected behavior:
/// - the finding is at line 4, column 1.
#[test]
fn a_line_ends_at_each_of_the_three_breaks() {
    let text = "[\r\n1,\n2,\r1e999]";
    let message = "The number 1e999 is too large for any double to hold.";
    assert_eq!(refused(text), [finding("/2", 4, 1, message)]);
}

/// A member of an object is written at its key, and any other value where it starts.
///
/// Scenario: an object with a member `a/b`, a member `~`, and a member `list` whose items are a number and an object, written over three lines, is parsed.
///
/// Expected behavior:
/// - the whole value is at line 1, column 1;
/// - `/a~1b` and `/~0` are each at their key;
/// - `/list` is at its key, `/list/0` and `/list/1` where each starts, and `/list/1/c` at its key;
/// - a pointer at which no value stands has no location.
#[test]
fn a_member_is_at_its_key_and_an_item_where_it_starts() {
    let text = "{\"a/b\": 1, \"~\": 2,\n  \"list\": [ 3,\n    {\"c\": 4}]}";
    let parsed = parse(text, Some(FILE)).unwrap();
    let at = |at: &Pointer| parsed.location(at).map(|found| (found.line, found.column));
    assert_eq!(at(&Pointer::root()), Some((1, 1)));
    assert_eq!(at(&Pointer::root().key("a/b")), Some((1, 2)));
    assert_eq!(Pointer::root().key("a/b").as_str(), "/a~1b");
    assert_eq!(at(&Pointer::root().key("~")), Some((1, 12)));
    assert_eq!(Pointer::root().key("~").as_str(), "/~0");
    assert_eq!(at(&pointer("/list")), Some((2, 3)));
    assert_eq!(at(&pointer("/list/0")), Some((2, 13)));
    assert_eq!(at(&pointer("/list/1")), Some((3, 5)));
    assert_eq!(at(&pointer("/list/1/c")), Some((3, 6)));
    assert_eq!(at(&pointer("/list/2")), None);
    assert_eq!(
        parsed.location(&pointer("/list")),
        Some(Location {
            file: FILE.to_owned(),
            line: 2,
            column: 3,
        })
    );
}

/// A text that is no file's is located nowhere: its findings and its values have no location.
///
/// Scenario: a text with a key named twice, and a text with none, are parsed with no file's name.
///
/// Expected behavior:
/// - the finding has no location, and is otherwise as of a file;
/// - no value of the parsed text has a location.
#[test]
fn a_text_that_is_no_file_s_is_located_nowhere() {
    let found = parse(r#"{"a": 1, "a": 2}"#, None).unwrap_err();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].at, pointer("/a"));
    assert_eq!(found[0].location, None);
    let parsed = parse(r#"{"a": 1}"#, None).unwrap();
    assert_eq!(parsed.location(&Pointer::root()), None);
    assert_eq!(parsed.location(&pointer("/a")), None);
}
