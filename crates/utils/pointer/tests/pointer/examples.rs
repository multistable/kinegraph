// SPDX-License-Identifier: Apache-2.0
//! The examples of RFC 6901 §5: the document, each pointer into it as its text, and the value that each points at.

use kinegraph_pointer::{Pointer, Step};
use serde_json::{Value, json};

use crate::built::{one_at_a_time, texts};

/// Returns the document of RFC 6901 §5.
fn document() -> Value {
    json!({
        "foo": ["bar", "baz"],
        "": 0,
        "a/b": 1,
        "c%d": 2,
        "e^f": 3,
        "g|h": 4,
        "i\\j": 5,
        "k\"l": 6,
        " ": 7,
        "m~n": 8
    })
}

/// Returns each pointer of RFC 6901 §5, as its text, the steps that it is built from, and the value that it points at.
fn examples() -> Vec<(&'static str, Vec<Step>, Value)> {
    let key = |key: &str| Step::Key(key.to_owned());
    vec![
        ("", vec![], document()),
        ("/foo", vec![key("foo")], json!(["bar", "baz"])),
        ("/foo/0", vec![key("foo"), Step::Index(0)], json!("bar")),
        ("/", vec![key("")], json!(0)),
        ("/a~1b", vec![key("a/b")], json!(1)),
        ("/c%d", vec![key("c%d")], json!(2)),
        ("/e^f", vec![key("e^f")], json!(3)),
        ("/g|h", vec![key("g|h")], json!(4)),
        ("/i\\j", vec![key("i\\j")], json!(5)),
        ("/k\"l", vec![key("k\"l")], json!(6)),
        ("/ ", vec![key(" ")], json!(7)),
        ("/m~0n", vec![key("m~n")], json!(8)),
    ]
}

/// Each pointer of the RFC's examples is read from its text, is what its steps build, reads back as those steps, and points at the RFC's value.
///
/// Scenario: each of the twelve pointers of RFC 6901 §5 is parsed from its text, built from its steps with `of` and one step at a time, read back by `steps`, and looked up in the RFC's document by `serde_json`.
///
/// Expected behavior:
/// - each text is read, and the pointer read is the one that `of` builds and the one that `key` and `index` build;
/// - each is written as its text;
/// - its steps are the keys and the indexes that built it, as text;
/// - `serde_json` finds the RFC's value at the text that the pointer writes.
#[test]
fn each_example_of_the_rfc_is_read_built_and_found() {
    let document = document();
    for (text, steps, value) in examples() {
        let read: Pointer = text.parse().unwrap();
        assert_eq!(read, Pointer::of(&steps), "{text}");
        assert_eq!(read, one_at_a_time(&steps), "{text}");
        assert_eq!(read.as_str(), text);
        assert_eq!(read.to_string(), text);
        assert_eq!(read.steps().collect::<Vec<_>>(), texts(&steps), "{text}");
        assert_eq!(document.pointer(read.as_str()), Some(&value), "{text}");
    }
}
