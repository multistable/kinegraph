// SPDX-License-Identifier: Apache-2.0
//! What a violation's `expected` keeps of what serde expected: serde's own words, read from serde's own readers and `serde_derive`'s at the version that `Cargo.lock` pins, and the library's own words for every other text, a reader's written by hand among them; and the whole number that the reader reads of a double past 2^53.

use std::collections::BTreeMap;
use std::ffi::CString;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6};
use std::num::{
    NonZeroI8, NonZeroI16, NonZeroI32, NonZeroI64, NonZeroI128, NonZeroIsize, NonZeroU8,
    NonZeroU16, NonZeroU32, NonZeroU64, NonZeroU128, NonZeroUsize, Saturating,
};
use std::ops::{Range, RangeFrom, RangeInclusive, RangeTo};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::read;
use super::said::{OWN_READER, WORDS, said};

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

/// An enum of a newtype variant, a tuple variant and a struct variant, which `serde_derive` reads.
#[expect(
    dead_code,
    reason = "`serde_derive` reads the fields, and the test reads only its refusals"
)]
#[derive(Debug, Deserialize)]
enum Variants {
    /// Of one field.
    New(u32),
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

/// An internally tagged enum, which `serde_derive` reads, one of whose variants holds an externally tagged enum, which serde reads out of what it first took whole.
#[derive(Debug, Deserialize)]
#[serde(tag = "kind")]
enum Internally {
    /// Of one field.
    One {
        /// The field.
        _first: u32,
    },
    /// Of an enum.
    Holds {
        /// The enum.
        _held: Variants,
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
    /// Of none.
    Done,
}

/// The names of a pick's two fields, read as `serde_derive` reads a field's name, which a value that is no text reaches.
#[derive(Debug, Deserialize)]
#[serde(field_identifier)]
enum Named {
    /// The first.
    First,
    /// The second.
    Second,
}

/// A pick of a field's name, which `serde_derive` reads.
#[derive(Debug, Deserialize)]
struct Pick {
    /// The name picked.
    _name: Named,
}

/// An adjacently tagged enum that takes no key but its tag and its content, which `serde_derive` reads.
#[expect(
    dead_code,
    reason = "`serde_derive` reads the fields, and the test reads only its refusals"
)]
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", content = "value", deny_unknown_fields)]
enum Strict {
    /// Of one value.
    One(u32),
}

/// Returns what the library's reader says was expected where it refuses a configuration as a `T`, or nothing where it reads it.
fn expected<T: DeserializeOwned>(given: &Value) -> Option<String> {
    read::<T>(given).err().map(|violation| violation.expected)
}

/// The texts of `WORDS` that no row of `serdes_own_words_are_kept` gives, since no JSON value that was tried reaches them through this library's reader: those of a borrowed value, which a configuration read into an owned type is not; those that serde writes only where a reader is not human-readable; the identifiers of the fields and variants of serde's own types, which a key, always a text, reaches only through `unknown_field` or `unknown_variant`; an option's, which the reader reads itself; an enum's, which the reader refuses itself before serde's readers of an enum do; the entries left in a map, since no reader of serde's or of `serde_derive`'s leaves an entry of a map unread; and those of a value that is ignored or held whole, which nothing refuses.
const NOT_RUN: [&str; 21] = [
    "a borrowed string",
    "a byte array",
    "a borrowed byte array",
    "a borrowed path",
    "os string",
    "`Unix` or `Windows`",
    "`V4` or `V6`",
    "a IpAddr",
    "a SocketAddr",
    "`secs` or `nanos`",
    "`secs_since_epoch` or `nanos_since_epoch`",
    "`start` or `end`",
    "`start`",
    "`end`",
    "`Unbounded`, `Included` or `Excluded`",
    "`Ok` or `Err`",
    "option",
    "enum",
    "1 element in map",
    "anything at all",
    "any value",
];

/// What the reader appends to what was expected where serde refused a place inside the one that it reached.
const INSIDE: &str = ", at a place inside this one";

/// Returns what serde's own readers of numbers say, each given a text, and of a nonzero number, each given 0.
fn numbers() -> Vec<(Option<String>, &'static str)> {
    let x = json!("x");
    let zero = json!(0);
    vec![
        (expected::<i8>(&x), "i8"),
        (expected::<i16>(&x), "i16"),
        (expected::<i32>(&x), "i32"),
        (expected::<i64>(&x), "i64"),
        (expected::<i128>(&x), "i128"),
        (expected::<isize>(&x), "isize"),
        (expected::<u8>(&x), "u8"),
        (expected::<u8>(&json!(300)), "u8"),
        (expected::<u16>(&x), "u16"),
        (expected::<u32>(&x), "u32"),
        (expected::<u64>(&x), "u64"),
        (expected::<u128>(&x), "u128"),
        (expected::<usize>(&x), "usize"),
        (expected::<f32>(&x), "f32"),
        (expected::<f64>(&x), "f64"),
        (expected::<NonZeroI8>(&zero), "a nonzero i8"),
        (expected::<NonZeroI16>(&zero), "a nonzero i16"),
        (expected::<NonZeroI32>(&zero), "a nonzero i32"),
        (expected::<NonZeroI64>(&zero), "a nonzero i64"),
        (expected::<NonZeroI128>(&zero), "a nonzero i128"),
        (expected::<NonZeroIsize>(&zero), "a nonzero isize"),
        (expected::<NonZeroU8>(&zero), "a nonzero u8"),
        (expected::<NonZeroU16>(&zero), "a nonzero u16"),
        (expected::<NonZeroU32>(&zero), "a nonzero u32"),
        (expected::<NonZeroU64>(&zero), "a nonzero u64"),
        (expected::<NonZeroU128>(&zero), "a nonzero u128"),
        (expected::<NonZeroUsize>(&zero), "a nonzero usize"),
        (
            expected::<Saturating<u8>>(&x),
            "integer with support for saturating semantics",
        ),
    ]
}

/// Returns what serde's own readers of what is not a number say, each given a value that it refuses.
fn values() -> Vec<(Option<String>, &'static str)> {
    let one = json!(1);
    vec![
        (expected::<bool>(&one), "a boolean"),
        (expected::<char>(&json!("ab")), "a character"),
        (expected::<String>(&one), "a string"),
        (expected::<CString>(&one), "byte array"),
        (expected::<()>(&one), "unit"),
        (expected::<Vec<u32>>(&json!({})), "a sequence"),
        (expected::<BTreeMap<String, u32>>(&json!([])), "a map"),
        (expected::<[u32; 0]>(&one), "an empty array"),
        (expected::<[u32; 2]>(&json!([1])), "an array of length 2"),
        (expected::<(u32, u32)>(&json!([1])), "a tuple of size 2"),
        (expected::<(u32,)>(&json!([1, 2])), "1 element in sequence"),
        (
            expected::<(u32, u32)>(&json!([1, 2, 3])),
            "2 elements in sequence",
        ),
        (expected::<Duration>(&one), "struct Duration"),
        (expected::<SystemTime>(&one), "struct SystemTime"),
        (expected::<Range<u32>>(&one), "struct Range"),
        (
            expected::<RangeInclusive<u32>>(&one),
            "struct RangeInclusive",
        ),
        (expected::<RangeFrom<u32>>(&one), "struct RangeFrom"),
        (expected::<RangeTo<u32>>(&one), "struct RangeTo"),
        (expected::<IpAddr>(&one), "IP address"),
        (expected::<Ipv4Addr>(&one), "IPv4 address"),
        (expected::<Ipv6Addr>(&one), "IPv6 address"),
        (expected::<SocketAddr>(&one), "socket address"),
        (expected::<SocketAddrV4>(&one), "IPv4 socket address"),
        (expected::<SocketAddrV6>(&one), "IPv6 socket address"),
        (expected::<PathBuf>(&one), "path string"),
    ]
}

/// Returns what `serde_derive`'s readers of structs say, of an enum's variants given as a text or a map of one key, and of a field's name given a value that is no text, each given a value that it refuses.
fn derived() -> Vec<(Option<String>, &'static str)> {
    vec![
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
        (expected::<Variants>(&json!("New")), "newtype variant"),
        (expected::<Variants>(&json!("Pair")), "tuple variant"),
        (expected::<Variants>(&json!("Fields")), "struct variant"),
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
            expected::<Pick>(&json!({"_name": true})),
            "field identifier",
        ),
        (
            expected::<Pick>(&json!({"_name": 5})),
            "field index 0 <= i < 2",
        ),
    ]
}

/// Returns what serde's and `serde_derive`'s readers of tagged enums say, each given a value that it refuses, among them an enum that serde reads out of what it first took whole.
fn tagged() -> Vec<(Option<String>, &'static str)> {
    let more = json!({"kind": "One", "value": 1, "other": 1});
    vec![
        (
            expected::<Internally>(&json!("x")),
            "internally tagged enum Internally",
        ),
        (
            expected::<Internally>(&json!({"kind": 5})),
            "variant index 0 <= i < 2",
        ),
        (
            expected::<Internally>(&json!({"kind": true})),
            "variant identifier",
        ),
        (
            expected::<Internally>(&json!(["One"])),
            "struct variant Internally::One with 1 element",
        ),
        (
            expected::<Internally>(&json!({"kind": "Holds", "_held": 5})),
            "string or map, at a place inside this one",
        ),
        (
            expected::<Internally>(&json!({"kind": "Holds", "_held": {"New": 1, "Pair": [1, 2]}})),
            "map with a single key",
        ),
        (
            expected::<Adjacently>(&json!("x")),
            "adjacently tagged enum Adjacently",
        ),
        (
            expected::<Adjacently>(&json!({"kind": "Done", "value": 1})),
            "unit variant Adjacently::Done",
        ),
        (
            expected::<Strict>(&more),
            "\"kind\" or \"value\", at a place inside this one",
        ),
    ]
}

/// serde's own readers and `serde_derive`'s refuse in words of a shape of serde's, which a violation keeps.
///
/// Scenario: the library's reader is given what each of serde's own readers refuses, of every number and nonzero number, a boolean, a character, a text, a C text, unit, a list, a map, arrays and tuples of the wrong length, a duration, an instant, ranges, addresses and a path; what `serde_derive`'s readers refuse, of a struct, a tuple struct, a unit struct, an enum's variants given as a text or a map of one key, a field's name given a value that is no text, and enums internally and adjacently tagged, with a tag that is no variant, and with an enum read out of what serde first took whole; and enum values that the reader itself refuses.
///
/// Expected behavior:
/// - each violation's `expected` is the words that serde, `serde_derive` or the library's reader writes for what it refused, as the serde that `Cargo.lock` pins writes them, and never `a value that the type's own reader takes`; so a version of serde that words one of the texts run here otherwise goes red;
/// - each text of `WORDS` is given by a row, or is one of `NOT_RUN`, so that a text added to `WORDS` is run here or named as not run.
#[test]
fn serdes_own_words_are_kept() {
    let rows = [numbers(), values(), derived(), tagged()].concat();
    for (said, serdes) in &rows {
        assert_eq!(said.as_deref(), Some(*serdes));
    }
    let given = (rows.iter())
        .map(|(_, serdes)| serdes.strip_suffix(INSIDE).unwrap_or(serdes))
        .collect::<Vec<_>>();
    for word in WORDS {
        assert!(
            given.contains(&word) != NOT_RUN.contains(&word),
            "`{word}` is given by a row and named as not run, or neither"
        );
    }
}

/// An adjacently tagged enum whose tag is no identifier, which `serde_derive` reads.
#[expect(
    dead_code,
    reason = "`serde_derive` reads the fields, and the test reads only its refusals"
)]
#[derive(Debug, Deserialize)]
#[serde(tag = "type-name", content = "value", deny_unknown_fields)]
enum Dashed {
    /// Of one value.
    One(u32),
}

/// A measure, whose reader written by hand refuses a number by writing it into serde's shape of a length, and a text in one of serde's own words.
#[derive(Debug)]
struct Measure;

impl<'de> Deserialize<'de> for Measure {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match Value::deserialize(deserializer)? {
            Value::Number(number) => {
                let length = format!("an array of length {number}");
                let found = serde::de::Unexpected::Other("number");
                Err(serde::de::Error::invalid_value(found, &length.as_str()))
            }
            Value::Null
            | Value::Bool(_)
            | Value::String(_)
            | Value::Array(_)
            | Value::Object(_) => Err(serde::de::Error::invalid_type(
                serde::de::Unexpected::Other("value"),
                &"a boolean",
            )),
        }
    }
}

/// What a reader written by hand writes in serde's shapes is kept: a count of digits, though it be the number that the reader refused, and a text that is whole one of serde's own words, as the doc of `serdes_own` says.
///
/// Scenario: a measure, whose reader written by hand refuses a number by writing it into serde's shape of a length and a text in serde's words for a boolean, is given `4242`, then `"x"`.
///
/// Expected behavior:
/// - the first is said as `an array of length 4242`, which holds the number refused;
/// - the second as `a boolean`.
#[test]
fn what_a_reader_written_by_hand_writes_in_serdes_shapes_is_kept() {
    let said = [
        expected::<Measure>(&json!(4242)),
        expected::<Measure>(&json!("x")),
    ];

    assert_eq!(
        said,
        [
            Some("an array of length 4242".to_owned()),
            Some("a boolean".to_owned())
        ]
    );
}

/// A text of serde's shape keeps a name only where it is an identifier, or identifiers joined by `::`, and a count only where it is digits; every other text, a reader's written by hand among them, is said in the library's own words.
///
/// Scenario: what was expected is said of texts of serde's shapes with a type's name, a variant's, a tag's or a count in them, and of texts that a reader written by hand could give: its own words, a name with a space or punctuation, a count in words or with a letter, a shape with nothing where its name stands, a nonzero number that serde does not read as one, and a text that may be a value; then an adjacently tagged enum whose tag, `type-name`, is no identifier is given a key more than its tag and its content.
///
/// Expected behavior:
/// - the first are kept as they are;
/// - each of the others is said as a value that the type's own reader takes;
/// - so is what `serde_derive` expected of the enum's keys, which names the tag that is no identifier.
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
    let more = json!({"type-name": "One", "value": 1, "other": 1});
    assert_eq!(
        expected::<Dashed>(&more),
        Some(format!("{OWN_READER}{INSIDE}"))
    );
}

/// A double of no fraction past 2^53 is read as the whole number of 64 bits that it is, and one past those whole numbers as a double.
///
/// Scenario: the reader reads into a JSON value the texts `1e19`, `9007199254740993.0`, `-9.0e18` and `1.8446744073709552e19`, each of which `serde_json` holds as a double.
///
/// Expected behavior:
/// - `1e19` is the whole number 10000000000000000000, of no sign;
/// - `9007199254740993.0` is 9007199254740992, the whole number that its double rounded it to;
/// - `-9.0e18` is the whole number -9000000000000000000, with a sign;
/// - `1.8446744073709552e19`, which is 2 to the 64th, past every whole number of 64 bits, is read as a double.
#[test]
fn a_double_of_no_fraction_past_2_to_the_53rd_is_read_as_its_whole_number() {
    let read_of = |text: &str| read::<Value>(&serde_json::from_str(text).unwrap()).unwrap();

    assert_eq!(read_of("1e19"), Value::from(10_000_000_000_000_000_000_u64));
    assert_eq!(
        read_of("9007199254740993.0"),
        Value::from(9_007_199_254_740_992_u64)
    );
    assert_eq!(
        read_of("-9.0e18"),
        Value::from(-9_000_000_000_000_000_000_i64)
    );
    assert_eq!(
        read_of("1.8446744073709552e19"),
        Value::from(18_446_744_073_709_551_616.0_f64)
    );
}
