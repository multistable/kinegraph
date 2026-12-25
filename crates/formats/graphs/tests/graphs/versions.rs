// SPDX-License-Identifier: Apache-2.0
//! The version of a file's format or of a protocol, against versions §1 and types §2.6: what [`One`] reads, and the three cases that [`StatedProtocol`] tells apart in an object.

use kinegraph_graphs::{One, StatedProtocol, Unspoken};
use serde_json::{Value, json};

use crate::version_texts::{no_whole_numbers, ones, others};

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

/// An object states the protocol's version 1, an unspoken version from 2 to 4,294,967,295, or none, told apart by its `protocol` alone, whatever else it holds.
///
/// Scenario: objects whose `protocol` holds each form of 1; `2` and the most that 32 bits hold, each written whole and with a zero fraction; whole numbers that are no version, `0`, `-1`, one past 32 bits, `1e30`, the most and the least that `serde_json` reads as an integer, and 2^64; numbers with a fraction and what is no number; and one with no `protocol`, are read for the version that they state; each holds a member `note` that no body takes beside it.
///
/// Expected behavior:
/// - each form of 1 states `One`, as [`One`] reads it;
/// - `2`, `2.0`, `4294967295` and `4294967295.0` each state an unspoken version;
/// - each whole number that is no version, a number with a fraction, a text, a boolean, null, a list, an object and a missing member state none.
#[test]
fn an_object_states_one_an_unspoken_version_or_none() {
    let stated = |protocol: Option<&str>| {
        let mut body = json!({"note": "beside"});
        if let Some(text) = protocol {
            body["protocol"] = serde_json::from_str(text).unwrap();
        }
        StatedProtocol::of(body.as_object().unwrap())
    };

    for text in ones() {
        assert_eq!(stated(Some(text)), StatedProtocol::One, "{text}");
    }
    for text in ["2", "2.0", "4294967295", "4294967295.0"] {
        assert_eq!(
            stated(Some(text)),
            StatedProtocol::Unspoken(Unspoken),
            "{text}"
        );
    }
    let no_versions = [
        "0",
        "-1",
        "4294967296",
        "1e30",
        "18446744073709551615",
        "-9223372036854775808",
        "18446744073709551616",
    ];
    for text in no_versions.into_iter().chain(no_whole_numbers()) {
        assert_eq!(stated(Some(text)), StatedProtocol::Unstated, "{text}");
    }
    assert_eq!(stated(None), StatedProtocol::Unstated);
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
