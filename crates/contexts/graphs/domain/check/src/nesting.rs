// SPDX-License-Identifier: Apache-2.0
//! How deep a file may nest, judged on its text before anything of it is parsed (bounds §1).

/// The most levels that a file may nest (bounds §1). A value that is no object and no list
/// nests 0 deep, and an object or a list one deeper than the deepest value that it holds, and
/// 1 deep where it holds none.
pub const MOST_NESTING: usize = 256;

/// Returns the byte offset of the bracket or the brace that opens a level past
/// [`MOST_NESTING`], where the text has one. One inside a text in double quotes opens nothing.
pub(crate) fn past_bound(text: &str) -> Option<usize> {
    let mut depth = 0_usize;
    let mut in_text = false;
    let mut escaped = false;
    for (offset, byte) in text.bytes().enumerate() {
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
                depth += 1;
                if depth > MOST_NESTING {
                    return Some(offset);
                }
            }
            b']' | b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    None
}

/// Returns the sentence of a file that nests past the bound.
pub(crate) fn message() -> String {
    format!("The file nests deeper than {MOST_NESTING} levels, the most that a file may.")
}
