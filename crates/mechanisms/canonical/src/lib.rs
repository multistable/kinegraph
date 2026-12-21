// SPDX-License-Identifier: Apache-2.0
//! The canonical form of a JSON value, as RFC 8785 writes it: in UTF-8, with no space
//! between, an object's keys in the order of their UTF-16 code units, each text with the
//! fewest escapes, and each number as ECMAScript writes the double nearest to it.
//!
//! Two values that differ only in the order of an object's keys, or in how a text or a
//! number is written, have one canonical form, and a canonical form read back is written the
//! same. A number is a double here: `1` and `1.0` are both written `1`, `-0` is written `0`,
//! and a whole number past 2^53 is written as the double nearest to it, so `9007199254740993`
//! is written `9007199254740992`.
//!
//! A list's form is made of its items' forms: `[`, each item's form with `,` between, and
//! `]`. So [`list`] makes the form of a list from forms already written, such as a key that
//! stands as a part of another key, and [`text`] and [`whole`] give the forms of a text and of
//! a whole number with no error, since neither can fail.
//!
//! `serde_json_canonicalizer` writes the form. [`canonical`] and [`text`] are the only places
//! that name it, so that another writer may take its place behind them.

use serde_json::Value;

/// Why a value has no canonical form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unwritten {
    /// The value holds a number that no finite double holds, and RFC 8785 writes no such
    /// number. Only `serde_json`'s feature `arbitrary_precision` makes a value that holds one.
    NumberNotFinite,
}

/// Returns the canonical form of `value`. A caller bounds how deep `value` nests before it
/// asks: the writer walks it by recursion with no bound of its own, so a value some thousands
/// deep ends the process with no error.
///
/// # Errors
///
/// Returns [`Unwritten::NumberNotFinite`] where `value` holds a number that no finite double
/// holds.
pub fn canonical(value: &Value) -> Result<Vec<u8>, Unwritten> {
    // Of a `serde_json` value, the writer refuses only such a number: a value's object holds
    // each key once, and a value holds no raw text, and writing into a `Vec` cannot fail.
    serde_json_canonicalizer::to_vec(value).map_err(|_| Unwritten::NumberNotFinite)
}

/// Returns the canonical form of `text`: the text between quotes, with the fewest escapes.
///
/// # Panics
///
/// Never: the package refuses only a number that no finite double holds, and a text holds no
/// number.
///
/// # Examples
///
/// ```
/// assert_eq!(kinegraph_canonical::text("a\"b"), r#""a\"b""#);
/// ```
#[must_use]
#[expect(
    clippy::expect_used,
    reason = "the package refuses only a number that no finite double holds, and a text holds no number"
)]
pub fn text(text: &str) -> String {
    serde_json_canonicalizer::to_string(&text).expect("a text has a canonical form")
}

/// Returns the canonical form of a whole number: its decimal digits. ECMAScript writes a whole
/// number that a double holds exactly as its digits, below 10^21, and every `u32` is one.
///
/// # Examples
///
/// ```
/// assert_eq!(kinegraph_canonical::whole(4_294_967_295), "4294967295");
/// ```
#[must_use]
pub fn whole(number: u32) -> String {
    number.to_string()
}

/// Returns the canonical form of the list whose items have the canonical forms `items`, in
/// their order: `[`, the forms with `,` between them, and `]`. Each item must be a canonical
/// form, and none is checked: what is given is written as it is.
///
/// # Examples
///
/// ```
/// use kinegraph_canonical::{list, text, whole};
///
/// let inner = list([text("restock").as_str(), list([]).as_str()]);
/// assert_eq!(list([text("r1").as_str(), inner.as_str(), whole(2).as_str()]), r#"["r1",["restock",[]],2]"#);
/// ```
#[must_use]
pub fn list<'a>(items: impl IntoIterator<Item = &'a str>) -> String {
    let items: Vec<&str> = items.into_iter().collect();
    format!("[{}]", items.join(","))
}
