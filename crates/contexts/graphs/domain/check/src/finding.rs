// SPDX-License-Identifier: Apache-2.0
//! A finding, and where in a file it is (types §3).

use crate::pointer::Pointer;

/// What the check reports of a file that it refuses: where, and what is wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The value that the finding is of.
    pub at: Pointer,
    /// Where the file writes it; none where the text is no file's.
    pub location: Option<Location>,
    /// What is wrong, in one sentence.
    pub message: String,
}

/// Where a file writes something: its line and its column, each counted from 1, the column in
/// code points.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    /// The file's name, as the check was given it.
    pub file: String,
    /// The line, from 1.
    pub line: usize,
    /// The column, from 1, in code points.
    pub column: usize,
}
