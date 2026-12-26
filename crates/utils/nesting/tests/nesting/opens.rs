// SPDX-License-Identifier: Apache-2.0
//! What bytes open as: the object or the array of their first byte that is no JSON white space, or neither.

use found::Found;
use kinegraph_nesting::opens;

/// Bytes open as an object or an array by their first byte that is no JSON white space, and as neither where that byte is another or there is none.
///
/// Scenario: an object after a space, a tab, a line feed and a carriage return; an array with nothing before it; an array after a space; a number; a text that holds a brace; a closing brace; bytes of white space alone; no bytes; and an array after a form feed, which JSON does not take as white space.
///
/// Expected behavior:
/// - the first is an object, the next two arrays;
/// - each of the rest is neither.
///
/// It breaks where a tab, a line feed or a carriage return is read as a byte that opens nothing.
#[test]
fn bytes_open_as_the_object_or_the_array_of_their_first_byte_that_is_no_space() {
    let rows: [(&[u8], Option<Found>); 9] = [
        (b" \t\n\r{\"a\": 1}", Some(Found::Object)),
        (b"[1]", Some(Found::Array)),
        (b" [", Some(Found::Array)),
        (b"1", None),
        (b"\"{\"", None),
        (b"}", None),
        (b" \t\n\r", None),
        (b"", None),
        (b"\x0c[", None),
    ];
    for (bytes, found) in rows {
        assert_eq!(opens(bytes), found, "{}", String::from_utf8_lossy(bytes));
    }
}
