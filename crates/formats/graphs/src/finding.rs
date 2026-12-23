// SPDX-License-Identifier: Apache-2.0
//! A finding: one thing that the check finds wrong, as it reports one, and where a file writes it (types §3).

use pointer::Pointer;
use schemars::JsonSchema;
use serde::Serialize;

/// One thing that the check finds wrong in a document, a manifest, a lock file or a scenario, as it reports one: `at`, a JSON Pointer (RFC 6901) into what it is of; `file`, `line` and `column`, where the check read a file; and `message`, one sentence that says what is wrong, and the mend where a page states one (types §3).
///
/// A finding of a deployment has no file, line or column, since a deployment gives its documents and its manifests in a request (types §3, deployments §2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(extend("dependentRequired" = {
    "file": ["line", "column"],
    "line": ["file", "column"],
    "column": ["file", "line"],
}))]
pub struct Finding {
    /// A JSON Pointer (RFC 6901) into the document, the manifest, the lock file or the scenario that the finding is of.
    pub at: Pointer,
    /// Where the file writes it, where the check read a file: the three fields together, or none.
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub location: Option<Location>,
    /// One sentence that says what is wrong, and the mend where a page states one.
    pub message: String,
}

/// Where a file writes something: the file's name, and its line and its column, each counted from 1, the column in code points.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Location {
    /// The file's name, as the check was given it.
    pub file: String,
    /// The line, from 1.
    #[schemars(range(min = 1))]
    pub line: usize,
    /// The column, from 1, in code points.
    #[schemars(range(min = 1))]
    pub column: usize,
}
