// SPDX-License-Identifier: Apache-2.0
//! The version of a format or of a protocol, against versions §1 and types §2.6: what [`One`] reads, and the three cases that [`StatedVersion`] tells apart in an object.

use kinegraph_graphs::{One, StatedVersion, Unspoken};
use serde_json::{Value, json};

/// Returns the values that the version 1 is written as: whole, and with a zero fraction, in three forms.
fn ones() -> [&'static str; 4] {
    ["1", "1.0", "1e0", "10e-1"]
}

/// Returns values that are no version 1, each read from its text: other whole numbers, numbers with a fraction, and what is no number.
fn others() -> [&'static str; 14] {
    [
        "2",
        "0",
        "-1",
        "2.0",
        "1e30",
        "1.5",
        "0.9999999999999999",
        "\"1\"",
        "true",
        "null",
        "[1]",
        "{}",
        "{\"version\": 1}",
        "\"one\"",
    ]
}

/// The version 1 is read from `1` and from `1.0`, and every other value is refused.
///
/// Scenario: `1`, `1.0`, `1e0` and `10e-1` are read as [`One`] from their text and from a JSON value, and so are other whole numbers, numbers with a fraction, a text, a boolean, null, a list and objects.
///
/// Expected behavior:
/// - each form of 1 is read as `One`, from its text and from its value, and is written `1`;
/// - each other value is refused, from its text and from its value.
#[test]
fn the_version_one_is_read_from_one_and_one_point_zero_alone() {
    for text in ones() {
        assert_eq!(serde_json::from_str::<One>(text).ok(), Some(One), "{text}");
        let value: Value = serde_json::from_str(text).unwrap();
        assert_eq!(
            serde_json::from_value::<One>(value).ok(),
            Some(One),
            "{text}"
        );
    }
    assert_eq!(serde_json::to_value(One).ok(), Some(json!(1)));
    for text in others() {
        assert_eq!(serde_json::from_str::<One>(text).ok(), None, "{text}");
        let value: Value = serde_json::from_str(text).unwrap();
        assert_eq!(serde_json::from_value::<One>(value).ok(), None, "{text}");
    }
}

/// An object states version 1, another whole number, or no version, and each is told apart before anything else of it is read.
///
/// Scenario: objects whose `protocol` holds each form of 1, other whole numbers, numbers with a fraction and what is no number, and one with no `protocol`, are read for the version that they state; each holds a member `note` that no body takes beside it.
///
/// Expected behavior:
/// - each form of 1 states `One`, as [`One`] reads it;
/// - `2`, `0`, `-1`, `2.0` and `1e30` each state an unspoken version;
/// - a number with a fraction, a text, a boolean, null, a list, an object and a missing member state none.
#[test]
fn an_object_states_one_another_whole_number_or_none() {
    let stated = |protocol: Option<&str>| {
        let mut body = json!({"note": "beside"});
        if let Some(text) = protocol {
            body["protocol"] = serde_json::from_str(text).unwrap();
        }
        StatedVersion::of(body.as_object().unwrap(), "protocol")
    };

    for text in ones() {
        assert_eq!(stated(Some(text)), StatedVersion::One, "{text}");
    }
    for text in ["2", "0", "-1", "2.0", "1e30"] {
        assert_eq!(
            stated(Some(text)),
            StatedVersion::Unspoken(Unspoken),
            "{text}"
        );
    }
    for text in others().into_iter().skip(5) {
        assert_eq!(stated(Some(text)), StatedVersion::Unstated, "{text}");
    }
    assert_eq!(stated(None), StatedVersion::Unstated);
}

/// A version that is not spoken says which are: 1 alone.
///
/// Scenario: what an unspoken version says is spoken is read.
///
/// Expected behavior:
/// - it is `[1]`, the number that `One` is written as.
#[test]
fn an_unspoken_version_says_that_one_is_spoken() {
    assert_eq!(Unspoken.speaks(), vec![1]);
    assert_eq!(serde_json::to_value(One).ok(), Some(json!(1)));
}
