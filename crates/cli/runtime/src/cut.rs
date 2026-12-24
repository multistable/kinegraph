// SPDX-License-Identifier: Apache-2.0
//! A text that the caller gave, as a line carries it: no longer than its first 128 characters, and followed by `…` where it was cut (command line §10 item 3).

/// How many characters of a text that the caller gave a line carries.
const CARRIED: usize = 128;

/// Returns `text` as a line carries it.
pub(crate) fn cut(text: &str) -> String {
    if text.chars().count() <= CARRIED {
        text.to_owned()
    } else {
        text.chars().take(CARRIED).chain(['…']).collect()
    }
}
