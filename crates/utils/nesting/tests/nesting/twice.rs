// SPDX-License-Identifier: Apache-2.0
//! A key named twice in one object of a JSON text: where the first one stands, none where every object names each key once, and none in a text that is no JSON.

use found::Found;
use kinegraph_nesting::{Twice, twice};
use pointer::Pointer;

/// The first key named twice is found where its second naming stands, in an object inside a list inside an object, with the kind of the value there; keys are compared as they read unescaped.
///
/// Scenario: texts whose object `o` holds the list `l`, whose second item names `c` twice, the second naming a list; that name `a` at the top and then `\u0061`, an object; that name `r` around an object that names `q` twice; and that name `a` twice, the second naming an object that names `b` twice.
///
/// Expected behavior:
/// - the first is found at `/o/l/1/c` as an array;
/// - the second at `/a` as an object;
/// - the third at `/p/q` as a number, the inner key, whose second naming comes first in the text;
/// - the fourth at `/a` as an object, the outer key, whose second naming comes before the inner one's.
#[test]
fn the_first_key_named_twice_is_found_where_it_stands() {
    let rows = [
        (
            r#"{"o": {"l": [{}, {"c": 1, "c": [1]}, 2]}, "z": 0}"#,
            "/o/l/1/c",
            Found::Array,
        ),
        (r#"{"a": 1, "\u0061": {}}"#, "/a", Found::Object),
        (
            r#"{"r": 1, "p": {"q": 1, "q": 2}, "r": 2}"#,
            "/p/q",
            Found::Number,
        ),
        (r#"{"a": 1, "a": {"b": 1, "b": 2}}"#, "/a", Found::Object),
    ];
    for (text, at, found) in rows {
        let Some(Twice {
            at: found_at,
            found: kind,
        }) = twice(text.as_bytes())
        else {
            panic!("no key named twice: {text}");
        };
        assert_eq!(
            (Pointer::of(&found_at).as_str(), kind),
            (at, found),
            "{text}"
        );
    }
}

/// Where every object names each key once, no key is found named twice, though one key stands in two objects.
///
/// Scenario: an object whose members `a` and `b` each name `k`, and whose member `k` is a list of two objects that each name `k`; a list of two objects of one key; and the number 1.
///
/// Expected behavior:
/// - none is found in each.
#[test]
fn none_is_found_where_each_object_names_a_key_once() {
    let texts = [
        r#"{"a": {"k": 1}, "b": {"k": 2}, "k": [{"k": 1}, {"k": 2}]}"#,
        r#"[{"k": 1}, {"k": 1}]"#,
        "1",
    ];
    for text in texts {
        assert_eq!(twice(text.as_bytes()), None, "{text}");
    }
}

/// A text that is not read as one JSON text holds no key found named twice.
///
/// Scenario: an object left open after naming `a` twice; two objects that each name `a` once; and an object that names `a` twice and nests one level past the bound.
///
/// Expected behavior:
/// - none is found in each.
#[test]
fn none_is_found_in_a_text_that_is_no_json() {
    let deeper = format!(
        r#"{{"a": 1, "a": {}1{}}}"#,
        "[".repeat(kinegraph_nesting::DEEPEST),
        "]".repeat(kinegraph_nesting::DEEPEST)
    );
    let texts = [
        r#"{"a": 1, "a": 2"#,
        r#"{"a": 1} {"a": 2}"#,
        deeper.as_str(),
    ];
    for text in texts {
        assert_eq!(twice(text.as_bytes()), None, "{text}");
    }
}
