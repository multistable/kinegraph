// SPDX-License-Identifier: Apache-2.0
//! Where a file writes a value: the line and the column, each from 1, the column in code points (types §3), a line ending at a line feed, at a carriage return and a line feed, or at a carriage return alone; and a finding written with its place in a file, or with none.

use graphs::{Location, Rule};
use kinegraph_check::parse;
use pointer::Pointer;
use serde_json::json;

use crate::parsing::{FILE, counted, finding, pointer, refused};

/// A column counts code points, however many bytes each takes.
///
/// Scenario: a list whose first item is a text of `é` and an emoji, of two and four bytes, and whose second is a number that no double holds.
///
/// Expected behavior:
/// - the finding's column is 8: the bracket, the quote, the two characters, the quote, the comma and the space stand before it, in 11 bytes.
#[test]
fn a_column_counts_code_points() {
    let text = "[\"\u{e9}\u{1f600}\", 1e999]";
    let message = "The number 1e999 is too large for any double to hold.";
    assert_eq!(
        refused(text),
        [finding("/1", 1, 8, Rule::OutOfBounds, message)]
    );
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
    assert_eq!(
        refused(text),
        [finding("/2", 4, 1, Rule::OutOfBounds, message)]
    );
}

/// A member of an object is written at its key, and any other value where it starts.
///
/// Scenario: an object with a member `a/b`, a member `~`, and a member `list` whose items are a number and an object, written over three lines, is parsed.
///
/// Expected behavior:
/// - the whole value is at line 1, column 1, and the whole of a text that opens with a line feed and two spaces at line 2, column 3, where it starts;
/// - `/a~1b` and `/~0` are each at their key;
/// - `/list` is at its key, `/list/0` and `/list/1` where each starts, and `/list/1/c` at its key;
/// - a pointer at which no value stands has no location, past the end of a list or below a number, nor one whose step is an index with a leading 0 or a sign.
#[test]
fn a_member_is_at_its_key_and_an_item_where_it_starts() {
    let text = "{\"a/b\": 1, \"~\": 2,\n  \"list\": [ 3,\n    {\"c\": 4}]}";
    let parsed = parse(text, Some(FILE)).unwrap();
    let at = |at: &Pointer| {
        parsed
            .location(at)
            .map(|found| (found.line.get(), found.column.get()))
    };
    assert_eq!(at(&Pointer::root()), Some((1, 1)));
    let indented = parse("\n  {\"a\": 1}", Some(FILE)).unwrap();
    let root = indented.location(&Pointer::root());
    assert_eq!(
        root.map(|found| (found.line.get(), found.column.get())),
        Some((2, 3))
    );
    assert_eq!(at(&Pointer::root().key("a/b")), Some((1, 2)));
    assert_eq!(Pointer::root().key("a/b").as_str(), "/a~1b");
    assert_eq!(at(&Pointer::root().key("~")), Some((1, 12)));
    assert_eq!(Pointer::root().key("~").as_str(), "/~0");
    assert_eq!(at(&pointer("/list")), Some((2, 3)));
    assert_eq!(at(&pointer("/list/0")), Some((2, 13)));
    assert_eq!(at(&pointer("/list/1")), Some((3, 5)));
    assert_eq!(at(&pointer("/list/1/c")), Some((3, 6)));
    assert_eq!(at(&pointer("/list/2")), None);
    assert_eq!(at(&pointer("/list/0").key("x")), None);
    assert_eq!(at(&pointer("/list").key("01")), None);
    assert_eq!(at(&pointer("/list").key("+1")), None);
    assert_eq!(
        parsed.location(&pointer("/list")),
        Some(Location {
            file: FILE.to_owned(),
            line: counted(2),
            column: counted(3),
        })
    );
}

/// A text that is no file's is located nowhere: its findings and its values have no location.
///
/// Scenario: a text with a key named twice, and a text with none, are parsed with no file's name.
///
/// Expected behavior:
/// - the finding has no location, and is otherwise the finding of the same text as a file's;
/// - no value of the parsed text has a location.
#[test]
fn a_text_that_is_no_file_s_is_located_nowhere() {
    let text = r#"{"a": 1, "a": 2}"#;
    let mut of_a_file = refused(text);
    assert_eq!(of_a_file.len(), 1);
    for found in &mut of_a_file {
        found.location = None;
    }
    assert_eq!(parse(text, None).unwrap_err(), of_a_file);
    let parsed = parse(r#"{"a": 1}"#, None).unwrap();
    assert_eq!(parsed.location(&Pointer::root()), None);
    assert_eq!(parsed.location(&pointer("/a")), None);
}

/// A text of a long key over many items is parsed and located with no copy of the key for each item, so that what the check keeps grows as the text does.
///
/// Scenario: an object whose one key is 200,000 bytes long holds a list of 50,000 numbers, about 300 KB in all, and is parsed as a file's; a pointer to each item would hold the whole key.
///
/// Expected behavior:
/// - the text is parsed, within the tests' time;
/// - the last item is located on line 1, at the column of its number.
#[test]
fn a_long_key_over_many_items_is_parsed_and_located() {
    let key = "k".repeat(200_000);
    let items = vec!["0"; 50_000].join(",");
    let text = format!("{{\"{key}\":[{items}]}}");
    let parsed = parse(&text, Some(FILE)).unwrap();
    let last = Pointer::root().key(&key).index(49_999);
    let found = parsed.location(&last).unwrap();
    assert_eq!(
        (found.line, found.column),
        (counted(1), counted(text.len() - 2))
    );
}

/// A finding is written with its place in a file beside `at`, as `file`, `line` and `column`, and with none of the three where the text is no file's (types §3).
///
/// Scenario: the text of a list whose second item, on line 2, is a number that no double holds is parsed as a file's, and as no file's.
///
/// Expected behavior:
/// - the file's finding is written with its `at`, its file, line 2, column 1, its rule and its message;
/// - the other is written with its `at`, its rule and its message alone.
#[test]
fn a_finding_is_written_with_its_place_in_a_file_or_with_none() {
    let text = "[1,\n2e999]";
    let message = "The number 2e999 is too large for any double to hold.";
    let of_a_file = refused(text).remove(0);
    let of_none = parse(text, None).unwrap_err().remove(0);

    assert_eq!(
        serde_json::to_value(&of_a_file).unwrap(),
        json!({"at": "/1", "file": FILE, "line": 2, "column": 1, "rule": "out_of_bounds", "message": message})
    );
    assert_eq!(
        serde_json::to_value(&of_none).unwrap(),
        json!({"at": "/1", "rule": "out_of_bounds", "message": message})
    );
}
