// SPDX-License-Identifier: Apache-2.0
//! A finding, and where in a file it is, and a deployment's finding, which has no place in a
//! file (types §3).

use pointer::Pointer;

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

/// A deployment's finding: where and what, with no file, line or column, since a deployment gives
/// its documents and its manifests in a request (types §3, deployments §2).
impl From<Finding> for graphs::Finding {
    fn from(finding: Finding) -> Self {
        Self {
            at: finding.at,
            message: finding.message,
        }
    }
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
