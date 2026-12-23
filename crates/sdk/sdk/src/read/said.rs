// SPDX-License-Identifier: Apache-2.0
//! What a violation's `expected` keeps of what serde expected: serde's own words, where their text has a shape that serde's own readers, `serde_derive` or this library's reader write and a name in it is an identifier, and else the library's own words, as errors §1 asks of `expected`. So a tag or a content that is no identifier, such as `type-name` or `@type`, is said in the library's own words, though serde's words name it.
//!
//! serde hands the reader no sign of who wrote what it expected: a reader that a kind's author wrote by hand gives its own words through the same calls as serde's own readers. So the shapes were read out of the sources of `serde_core`, where most of the readers' words are written, `serde` and `serde_derive` 1.0.228, and a test holds them at the version that `Cargo.lock` pins: it runs serde's own readers and `serde_derive`'s through the library's reader and holds that their words are kept, so that a version of serde that words one of the texts that the test runs otherwise goes red; it names each text of `WORDS` that no JSON value it tried reaches through this reader, and it fails where a text is neither run nor named. Where serde's words are not kept, the library writes the words that the Python package writes where it keeps none of `pydantic`'s. The Python package keeps less out: a context of a kind's own making in one of `pydantic`'s own error types passes whole into its message, as the head of `python/kinegraph/src/kinegraph/manifested.py` says.

use serde::de::Expected;

/// What `expected` says where serde's words are not kept, and where a reader written by hand refuses a value in a message.
pub(super) const OWN_READER: &str = "a value that the type's own reader takes";

/// The words of serde's own readers and of this library's reader that hold no name and no number.
pub(super) const WORDS: [&str; 47] = [
    "unit",
    "a boolean",
    "a character",
    "a string",
    "a borrowed string",
    "a byte array",
    "a borrowed byte array",
    "byte array",
    "option",
    "a sequence",
    "a map",
    "an empty array",
    "integer with support for saturating semantics",
    "a borrowed path",
    "path string",
    "os string",
    "`Unix` or `Windows`",
    "IP address",
    "IPv4 address",
    "IPv6 address",
    "socket address",
    "IPv4 socket address",
    "IPv6 socket address",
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
    "anything at all",
    "any value",
    "variant identifier",
    "field identifier",
    "map with a single key",
    "string or map",
    "enum",
    "newtype variant",
    "tuple variant",
    "struct variant",
    "1 element in sequence",
    "1 element in map",
    // This library's reader's own, of an enum's value.
    "a text or a map of one key",
    "a map of one key, the variant",
];

/// The numbers that serde reads, each named as serde names it; the first twelve are whole.
const NUMBERS: [&str; 14] = [
    "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize", "f32",
    "f64",
];

/// What `serde_derive` writes before a type's name, or before a type's and a variant's joined by `::`, and what serde writes before an enum's name.
const BEFORE_A_NAME: [&str; 10] = [
    "struct ",
    "tuple struct ",
    "unit struct ",
    "enum ",
    "internally tagged enum ",
    "adjacently tagged enum ",
    "struct variant ",
    "tuple variant ",
    "unit variant ",
    "variant of enum ",
];

/// What serde and `serde_derive` write before a length or a count.
const BEFORE_A_COUNT: [&str; 4] = [
    "an array of length ",
    "a tuple of size ",
    "variant index 0 <= i < ",
    "field index 0 <= i < ",
];

/// What serde writes after a count of more than one.
const AFTER_A_COUNT: [&str; 2] = [" elements in sequence", " elements in map"];

/// Returns what was expected, as a violation says it: serde's words where they have a shape of serde's own, else the library's own words.
pub(super) fn said(expected: &dyn Expected) -> String {
    let text = expected.to_string();
    if serdes_own(&text) {
        text
    } else {
        OWN_READER.to_owned()
    }
}

/// Returns whether a text has a shape that serde's own readers, `serde_derive` or this library's reader write.
///
/// A shape holds a name only where `serde_derive` or serde writes a type's, a variant's, a tag's or a content's name, and there the name must be a Rust identifier of ASCII letters, digits and `_`, or such identifiers joined by `::`; it holds a number only where serde writes a length or a count, and there the number must be digits alone.
///
/// So what of a kind's code `expected` can hold is this, and nothing else:
/// - in serde's shapes, a type's, a variant's, a tag's or a content's name, where it is an identifier or identifiers joined by `::`;
/// - in serde's shapes, a count of digits alone, which `serde_derive` writes of the type and a reader written by hand can write too, though it be the number that the reader refused;
/// - an identifier that a reader written by hand writes into one of serde's shapes, which the judge cannot tell from a name, though it be the value that the reader refused;
/// - through `unknown_field` and `unknown_variant`, which do not pass here, the names of the type's fields or variants as the type writes them, whatever their characters;
/// - a text that a reader written by hand gives and that is whole one of serde's own words, which holds nothing of a value.
///
/// Every other text that a reader written by hand gives is said in the library's own words.
fn serdes_own(text: &str) -> bool {
    WORDS.contains(&text)
        || NUMBERS.contains(&text)
        || text
            .strip_prefix("a nonzero ")
            .is_some_and(|number| NUMBERS[..12].contains(&number))
        || derived(text)
        || (BEFORE_A_COUNT.iter()).any(|before| text.strip_prefix(before).is_some_and(is_count))
        || (AFTER_A_COUNT.iter()).any(|after| text.strip_suffix(after).is_some_and(is_count))
        || tagged(text)
}

/// Returns whether a text is `serde_derive`'s name of a type, or of a type's variant, with the count of its elements where it was read from a sequence of another length.
fn derived(text: &str) -> bool {
    let named = text
        .strip_suffix(" with 1 element")
        .or_else(|| {
            let counted = text.strip_suffix(" elements")?;
            let (named, count) = counted.rsplit_once(" with ")?;
            is_count(count).then_some(named)
        })
        .unwrap_or(text);
    (BEFORE_A_NAME.iter()).any(|before| named.strip_prefix(before).is_some_and(is_path))
}

/// Returns whether a text is serde's of a tagged enum's tag or content: "a type tag `t` or any other value", "\"t\" or \"c\"", or "\"t\", \"c\", or other ignored fields".
fn tagged(text: &str) -> bool {
    let typed = text
        .strip_prefix("a type tag `")
        .and_then(|rest| rest.strip_suffix("` or any other value"));
    let names = text
        .strip_suffix(", or other ignored fields")
        .map_or_else(|| text.split_once(" or "), |named| named.split_once(", "));
    typed.is_some_and(is_identifier)
        || names.is_some_and(|(tag, content)| is_quoted(tag) && is_quoted(content))
}

/// Returns whether a text is an identifier between double quotes, as `{:?}` writes one.
fn is_quoted(text: &str) -> bool {
    text.strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .is_some_and(is_identifier)
}

/// Returns whether a text is Rust identifiers joined by `::`.
fn is_path(text: &str) -> bool {
    text.split("::").all(is_identifier)
}

/// Returns whether a text is a Rust identifier of ASCII: a letter or `_`, then letters, digits and `_`.
fn is_identifier(text: &str) -> bool {
    let mut characters = text.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && characters.all(|each| each.is_ascii_alphanumeric() || each == '_')
}

/// Returns whether a text is a count: digits alone.
fn is_count(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|each| each.is_ascii_digit())
}
