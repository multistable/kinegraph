// SPDX-License-Identifier: Apache-2.0
//! The check, as far as a file's text: the text parsed into one JSON value, with where each
//! value in it is written, or refused with findings.
//!
//! The text is JSON as RFC 8259 writes it, and no more: no comment, no comma after the last
//! item, no text in single quotes, no number in hexadecimal or with a plus sign, and one value.
//! How deep it nests is judged before anything of it is parsed, so a text that nests deeper
//! than [`MOST_NESTING`] is refused at the bracket that opens the level past it, however deep
//! it goes (bounds §1). Each number is taken as the double nearest to it, so `1` and `1.0` are
//! one value and a whole number past 2^53 is the double nearest to it (types §2.6); a number
//! that no finite double holds is refused where it is written, and so is the second of two
//! keys of one name in an object (document §7).
//!
//! A finding says where it is: `at`, a JSON Pointer, and, where the text is a file's, the file,
//! the line and the column, each counted from 1 and the column in code points (types §3).
//! Findings stand in the order in which the text writes what they are of.
//! The check opens no file: it is given the text and the file's name.

mod finding;
mod lines;
mod nesting;
mod parse;
mod pointer;
mod syntax;

pub use finding::{Finding, Location};
pub use nesting::MOST_NESTING;
pub use parse::{Parsed, parse};
pub use pointer::Pointer;
