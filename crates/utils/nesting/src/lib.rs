// SPDX-License-Identifier: Apache-2.0
//! How deep JSON's bytes nest: the bracket or the brace that opens the first level past a bound, counted outside texts in double quotes, in one pass that holds no stack; and [`DEEPEST`], the bound on how deep what kinegraph reads may nest.
//!
//! An object or a list opens a level and its closing brace or bracket closes one. A bracket or a brace inside a text in double quotes opens and closes nothing, and inside a text a backslash escapes the byte after it, so an escaped quote ends no text. The bytes need not be JSON: whatever else they hold is left to a reader of JSON. The bound is the caller's to give, and [`DEEPEST`] is the one that kinegraph states once, which every reader and every writer that counts how deep its bytes nest by [`past`] gives, the check of a file and the reader of a request's body among them.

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
