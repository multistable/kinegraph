// SPDX-License-Identifier: Apache-2.0
//! What a violation's `expected` keeps of what serde expected: serde's own words, read from serde's own readers and `serde_derive`'s at the version that `Cargo.lock` pins, and the library's own words for every other text, a reader's written by hand among them.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::num::{NonZeroU32, Saturating};
use std::ops::Range;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::read;
use super::said::{OWN_READER, said};

/// A struct of two fields, which `serde_derive` reads.
#[derive(Debug, Deserialize)]
struct Fields {
    /// The first.
    _first: u32,
    /// The second.
    _second: u32,
}

/// A tuple struct of two fields, which `serde_derive` reads.
#[expect(
    dead_code,
    reason = "`serde_derive` reads the fields, and the test reads only its refusals"
)]
#[derive(Debug, Deserialize)]
struct Pair(u32, u32);

/// A unit struct, which `serde_derive` reads.
#[derive(Debug, Deserialize)]
struct Nothing;

/// An enum of a tuple variant and a struct variant, which `serde_derive` reads.
#[expect(
    dead_code,
    reason = "`serde_derive` reads the fields, and the test reads only its refusals"
)]
#[derive(Debug, Deserialize)]
enum Variants {
    /// Of two fields in order.
    Pair(u32, u32),
    /// Of two fields by name.
    Fields {
        /// The first.
        _first: u32,
        /// The second.
        _second: u32,
    },
}

/// An internally tagged enum, which `serde_derive` reads.
#[derive(Debug, Deserialize)]
#[serde(tag = "kind")]
enum Internally {
    /// Of one field.
    One {
        /// The field.
        _first: u32,
    },
}

/// An adjacently tagged enum, which `serde_derive` reads.
#[expect(
    dead_code,
    reason = "`serde_derive` reads the fields, and the test reads only its refusals"
)]
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", content = "value")]
enum Adjacently {
    /// Of one value.
    One(u32),
}

/// Returns what the library's reader says was expected where it refuses a configuration as a `T`, or nothing where it reads it.
fn expected<T: DeserializeOwned>(given: &Value) -> Option<String> {
    read::<T>(given).err().map(|violation| violation.expected)
}

/// serde's own readers and `serde_derive`'s refuse in words of a shape of serde's, which a violation keeps.
///
/// Scenario: the library's reader is given what each of serde's own readers refuses, of numbers, a boolean, a character, a text, unit, a list, a map, arrays and tuples of the wrong length, a duration, an instant, a range, addresses and a path, and what `serde_derive`'s readers refuse, of a struct, a tuple struct, a unit struct, an enum's tuple and struct variants, and enums internally and adjacently tagged, and enum values that the reader itself refuses.
///
/// Expected behavior:
/// - each violation's `expected` is serde's own words for what it refused, as serde 1.0.228 writes them, and never the library's own words; so a version of serde that words one otherwise goes red here.
#[test]
fn serdes_own_words_are_kept() {
    let rows = [
        (expected::<u8>(&json!("x")), "u8"),
        (expected::<u8>(&json!(300)), "u8"),
        (expected::<i64>(&json!("x")), "i64"),
        (expected::<f64>(&json!("x")), "f64"),
        (expected::<NonZeroU32>(&json!(0)), "a nonzero u32"),
        (
            expected::<Saturating<u8>>(&json!("x")),
            "integer with support for saturating semantics",
        ),
        (expected::<bool>(&json!(1)), "a boolean"),
        (expected::<char>(&json!("ab")), "a character"),
        (expected::<String>(&json!(1)), "a string"),
        (expected::<()>(&json!(1)), "unit"),
        (expected::<Vec<u32>>(&json!({})), "a sequence"),
        (expected::<BTreeMap<String, u32>>(&json!([])), "a map"),
        (expected::<[u32; 0]>(&json!(1)), "an empty array"),
        (expected::<[u32; 2]>(&json!([1])), "an array of length 2"),
        (expected::<(u32, u32)>(&json!([1])), "a tuple of size 2"),
        (expected::<(u32,)>(&json!([1, 2])), "1 element in sequence"),
        (
            expected::<(u32, u32)>(&json!([1, 2, 3])),
            "2 elements in sequence",
        ),
        (expected::<Duration>(&json!("x")), "struct Duration"),
        (expected::<SystemTime>(&json!("x")), "struct SystemTime"),
        (expected::<Range<u32>>(&json!("x")), "struct Range"),
        (expected::<IpAddr>(&json!(1)), "IP address"),
        (expected::<Ipv4Addr>(&json!(1)), "IPv4 address"),
        (expected::<SocketAddr>(&json!(1)), "socket address"),
        (expected::<PathBuf>(&json!(1)), "path string"),
        (expected::<Fields>(&json!("x")), "struct Fields"),
        (
            expected::<Fields>(&json!([1])),
            "struct Fields with 2 elements",
        ),
        (expected::<Pair>(&json!("x")), "tuple struct Pair"),
        (
            expected::<Pair>(&json!([1])),
            "tuple struct Pair with 2 elements",
        ),
        (expected::<Nothing>(&json!(1)), "unit struct Nothing"),
        (
            expected::<Variants>(&json!({"Pair": "x"})),
            "tuple variant Variants::Pair",
        ),
        (
            expected::<Variants>(&json!({"Pair": [1]})),
            "tuple variant Variants::Pair with 2 elements",
        ),
        (
            expected::<Variants>(&json!({"Fields": "x"})),
            "struct variant Variants::Fields",
        ),
        (
            expected::<Variants>(&json!(1)),
            "a text or a map of one key",
        ),
        (
            expected::<Variants>(&json!({"Pair": [1, 2], "Fields": {}})),
            "a map of one key, the variant",
        ),
        (
            expected::<Internally>(&json!("x")),
            "internally tagged enum Internally",
        ),
        (
            expected::<Adjacently>(&json!("x")),
            "adjacently tagged enum Adjacently",
        ),
    ];
    for (said, serdes) in rows {
        assert_eq!(said.as_deref(), Some(serdes));
    }
}

/// A text of serde's shape keeps a name only where it is an identifier, or identifiers joined by `::`, and a count only where it is digits; every other text, a reader's written by hand among them, is said in the library's own words.
///
/// Scenario: what was expected is said of texts of serde's shapes with a type's name, a variant's, a tag's or a count in them, and of texts that a reader written by hand could give: its own words, a name with a space or punctuation, a count in words or with a letter, a shape with nothing where its name stands, a nonzero number that serde does not read as one, and a text that may be a value.
///
/// Expected behavior:
/// - the first are kept as they are;
/// - each of the others is said as a value that the type's own reader takes.
#[test]
fn a_text_of_no_shape_of_serdes_is_said_in_the_librarys_own_words() {
    let kept = [
        "enum Bound",
        "struct shop::Order",
        "struct variant Kind::Fields with 1 element",
        "unit variant Kind::Done",
        "variant of enum Kind",
        "variant index 0 <= i < 3",
        "field index 0 <= i < 2",
        "3 elements in map",
        "a type tag `kind` or any other value",
        "\"kind\" or \"value\"",
        "\"kind\", \"value\", or other ignored fields",
    ];
    for text in kept {
        assert_eq!(said(&text), text);
    }
    let own = [
        "a tag",
        "an amount of at least one cent",
        "struct a-b",
        "struct Order with two elements",
        "struct Order::",
        "struct ",
        "an array of length 2x",
        "an array of length ",
        "u8 ",
        "a nonzero f64",
        "a type tag `$kind` or any other value",
        "\"kind\" or \"a value\"",
        "XYZW-secret-text",
    ];
    for text in own {
        assert_eq!(said(&text), OWN_READER, "{text}");
    }
}
