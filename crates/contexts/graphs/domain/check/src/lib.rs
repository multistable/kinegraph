// SPDX-License-Identifier: Apache-2.0
//! The check, as far as a file's text: the text parsed into one JSON value, with where each
//! value in it is written, or refused with findings.
//!
//! The text is JSON as RFC 8259 writes it, and no more: no comment, no comma after the last
//! item, no text in single quotes, no number in hexadecimal or with a plus sign, no control
//! character in a text, outside a text no white space but JSON's four and no character beyond
//! ASCII, and one value. A pass over the text judges, apart, each character that JSON writes
//! nowhere or in a text only as an escape, and how deep the text nests, as `nesting` counts it:
//! one that nests deeper than [`MOST_NESTING`] is refused at the bracket that opens the level
//! past it, however deep it goes (bounds §1). Of the two faults, the pass's is the one written
//! first. The parser judges the rest. A `\u` escape that writes half of a surrogate pair
//! alone, which RFC 8259's grammar writes, is refused too, as `serde_json` refuses it: no
//! Unicode text can hold it.
//!
//! A text that is not JSON, or nests too deep, has one finding, the first fault in it, which
//! says why: where the pass and the parser both refuse it, the one that stands first in the
//! text, and the pass where both stand at one place. Only a text that is JSON has one for each
//! thing wrong in it: each number that no finite double holds, and the second of two keys of
//! one name in an object (document §7). Each number is taken as the double nearest to it, so
//! `1` and `1.0` are one value and a whole number past 2^53 is the double nearest to it
//! (types §2.6).
//!
//! A finding says where it is: `at`, a JSON Pointer, and, where the text is a file's, the file,
//! the line and the column, each counted from 1 and the column in code points (types §3). A
//! member of an object is written at its key, and any other value where it starts. Findings
//! stand in the order of the text, and of two at one key, the key's before its number's.
//! The check opens no file: it is given the text and the file's name.

mod finding;
mod lines;
mod parse;
mod scan;
mod syntax;

pub use finding::{Finding, Location};
pub use parse::{Parsed, parse};
pub use scan::MOST_NESTING;
