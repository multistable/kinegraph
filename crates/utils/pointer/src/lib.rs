// SPDX-License-Identifier: Apache-2.0
//! A JSON Pointer (RFC 6901): the keys and indexes from the whole of a value down to one value in it.
//!
//! A [`Pointer`] is built from its steps ([`Pointer::of`], or [`Pointer::key`] and [`Pointer::index`] one at a time), or read from its text ([`str::parse`]), and only a text that the RFC writes becomes one: empty, or steps each led by `/`, with `~` followed by `0` or `1` alone. [`Pointer::read_leniently`] reads, besides, a `~` that escapes nothing as itself, as a JSON Schema package writes a reference's target, and holds the RFC's text of what it read. So whatever holds a `Pointer` holds the RFC's text, and its steps ([`Pointer::steps`]) read back as they were given, as text. A step that the text gives is a key or an index alike; [`array_index`] reads it as an index only as the RFC writes one. serde writes a pointer as its text and reads it through the parse, and its schema is a string with the RFC's pattern.

mod pointer;
mod step;

pub use pointer::{NotAPointer, Pointer};
pub use step::{Step, array_index};
