// SPDX-License-Identifier: Apache-2.0
//! How deep JSON's bytes nest: the bracket or the brace that opens the first level past a bound, counted outside texts in double quotes, in one pass that holds no stack; [`DEEPEST`], the bound on how deep what kinegraph reads may nest; [`read_json`], which reads a JSON text within it; and [`twice`], which finds the first key named twice in one of its objects.
//!
//! An object or a list opens a level and its closing brace or bracket closes one. A bracket or a brace inside a text in double quotes opens and closes nothing, and inside a text a backslash escapes the byte after it, so an escaped quote ends no text. The bytes need not be JSON for [`past`], and its bound is the caller's to give; [`DEEPEST`] is the one that kinegraph states once, which every writer that counts how deep its bytes nest gives. [`read_json`] reads a JSON text within [`DEEPEST`] with `serde_json`'s own limit, which is lower, switched off, and every reader of a text that may hold a value calls it. The check, whose parser is another, gives [`DEEPEST`] to [`past`] itself. [`opens`] says whether bytes open as an object or an array, which is what a text that nests too deep is found as.

mod twice;

use std::marker::PhantomData;

use found::Found;
use serde::de::{DeserializeOwned, DeserializeSeed};

pub use twice::{Twice, twice};

/// The deepest that anything read nests: 256 levels, twice the 128 that a value may, since a value stands inside what carries it and one at its bound must be read there to be judged (bounds §1). A value that is no object and no list nests 0 deep, an object or a list one deeper than the deepest value that it holds, and 1 deep where it holds none.
pub const DEEPEST: usize = 256;

/// Returns the offset in `bytes` of the bracket or the brace that opens the first level past `most`, outside texts in double quotes; none where they nest `most` levels deep at most.
///
/// A closing bracket or brace closes one level, whichever opened it, and one that closes none is counted as nothing. The pass ends at the offset that it returns, so bytes nested however deep are counted in one pass, with no stack.
///
/// # Examples
///
/// ```
/// use kinegraph_nesting::past;
///
/// assert_eq!(past(br#"[{"a": [1]}]"#, 3), None);
/// assert_eq!(past(br#"[{"a": [1]}]"#, 2), Some(7));
/// assert_eq!(past(br#"["[[[", "\"[["]"#, 1), None);
/// ```
#[must_use]
pub fn past(bytes: &[u8], most: usize) -> Option<usize> {
    let mut depth = 0_usize;
    let mut in_text = false;
    let mut escaped = false;
    for (offset, &byte) in bytes.iter().enumerate() {
        if in_text {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_text = false;
            }
            continue;
        }
        match byte {
            b'"' => in_text = true,
            b'[' | b'{' => {
                depth = depth.saturating_add(1);
                if depth > most {
                    return Some(offset);
                }
            }
            b']' | b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    None
}

/// Returns the kind of value that the first byte of `bytes` that is no JSON white space opens: an object at `{`, and an array at `[`; none at any other byte, or where there is none. A text that nests deeper than its bound opens with one of the two, since only an object or an array nests, so this says what such a text is found as.
///
/// # Examples
///
/// ```
/// use found::Found;
/// use kinegraph_nesting::opens;
///
/// assert_eq!(opens(b" \n{\"a\": [1]}"), Some(Found::Object));
/// assert_eq!(opens(b"[1]"), Some(Found::Array));
/// assert_eq!(opens(b"1"), None);
/// ```
#[must_use]
pub fn opens(bytes: &[u8]) -> Option<Found> {
    let first = bytes
        .iter()
        .find(|byte| !matches!(byte, b' ' | b'\t' | b'\n' | b'\r'));
    match first {
        Some(b'{') => Some(Found::Object),
        Some(b'[') => Some(Found::Array),
        Some(_) | None => None,
    }
}

/// Why a JSON text is not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    /// It nests deeper than [`DEEPEST`], as [`past`] counts it.
    TooDeep,
    /// It is not JSON, it holds more than one value, or what it holds does not read as what was asked for.
    NotRead,
}

/// Returns the one `T` that the JSON text `bytes` holds, read as [`read_json_with`] reads it.
///
/// # Errors
///
/// [`Unread::TooDeep`] where `bytes` nest deeper than [`DEEPEST`], and [`Unread::NotRead`] where they are not JSON, hold more than one value, or do not read as a `T`.
///
/// # Examples
///
/// ```
/// use kinegraph_nesting::{DEEPEST, Unread, read_json};
/// use serde_json::Value;
///
/// let deepest = format!("{}{}", "[".repeat(DEEPEST), "]".repeat(DEEPEST));
/// assert!(read_json::<Value>(deepest.as_bytes()).is_ok());
/// assert_eq!(read_json::<Value>(format!("[{deepest}]").as_bytes()), Err(Unread::TooDeep));
/// assert_eq!(read_json::<Value>(b"[] []"), Err(Unread::NotRead));
/// ```
pub fn read_json<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, Unread> {
    read_json_with(bytes, PhantomData)
}

/// Returns what `seed` reads of the one value that the JSON text `bytes` holds, with white space alone around it, where it nests no deeper than [`DEEPEST`]. The nesting is counted first, by [`past`], and the text is then read with `serde_json`'s own bound on depth switched off: that bound reads 127 levels, fewer than a value at its bound needs once something carries it (bounds §1).
///
/// # Errors
///
/// [`Unread::TooDeep`] where `bytes` nest deeper than [`DEEPEST`], and [`Unread::NotRead`] where they are not JSON, hold more than one value, or do not read as `seed` reads.
pub fn read_json_with<'de, S: DeserializeSeed<'de>>(
    bytes: &'de [u8],
    seed: S,
) -> Result<S::Value, Unread> {
    if past(bytes, DEEPEST).is_some() {
        return Err(Unread::TooDeep);
    }
    let mut reader = serde_json::Deserializer::from_slice(bytes);
    reader.disable_recursion_limit();
    let value = seed.deserialize(&mut reader).map_err(|_| Unread::NotRead)?;
    reader.end().map_err(|_| Unread::NotRead)?;
    Ok(value)
}
