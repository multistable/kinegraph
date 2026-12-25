// SPDX-License-Identifier: Apache-2.0
//! A finding: one thing that the check finds wrong, as it reports one, and where a file writes it (types §3).

use std::num::NonZeroU32;

use pointer::Pointer;
use schemars::JsonSchema;
use serde::Serialize;

use crate::Rule;
use crate::rule::LOWER_WORDS_PATTERN;

/// One thing that the check finds wrong in a document, a manifest, a lock file or a scenario, as it reports one: `at`, a JSON Pointer (RFC 6901) into what it is of; `file`, `line` and `column`, where the check read a file; `rule`, the name of what the check found, one of a list that is generated for every client; and `message`, one sentence that says what is wrong, and the mend where a page states one (types §3).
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
    /// The name of what the check found, one of a list that is generated for every client, `contracts/rules.json`, each rule with what it means, how it is mended and an example. A later release may add rules, and a reader takes a finding whose rule it does not know by its `at` and its `message`.
    #[schemars(with = "String", pattern(LOWER_WORDS_PATTERN))]
    pub rule: Rule,
    /// One sentence that says what is wrong, and the mend where a page states one.
    pub message: String,
}

/// Where a file writes something: the file's name, and its line and its column, each counted from 1, the column in code points, and each held in 32 bits, as every line and column that the program publishes is (types §2.6).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Location {
    /// The file's name, as the check was given it.
    pub file: String,
    /// The line, from 1.
    pub line: NonZeroU32,
    /// The column, from 1, in code points.
    pub column: NonZeroU32,
}

impl Location {
    /// Returns `count`, a line or a column counted from 1, as a published line or column writes it: the count itself, or the greatest that is written, 4,294,967,295, where the count is past it, and 1 where it is 0, which no count from 1 is.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::Location;
    ///
    /// assert_eq!(Location::counted(3).get(), 3);
    /// assert_eq!(Location::counted(usize::MAX).get(), u32::MAX);
    /// ```
    #[must_use]
    pub fn counted(count: usize) -> NonZeroU32 {
        u32::try_from(count).map_or(NonZeroU32::MAX, |count| {
            NonZeroU32::new(count).unwrap_or(NonZeroU32::MIN)
        })
    }
}
