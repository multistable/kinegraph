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
//! `serde_json_canonicalizer` writes the form. [`canonical`] is the only place that names
//! it, so that another writer may take its place behind the one function.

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
