// SPDX-License-Identifier: Apache-2.0
//! A finding: one thing that the check finds wrong, as it reports one (types §3).

use pointer::Pointer;
use schemars::JsonSchema;
use serde::Serialize;

/// One thing that the check finds wrong in a document, a manifest or a lock file, as it reports one: `at`, a JSON Pointer (RFC 6901) into what it is of, and `message`, one sentence that says what is wrong, and the mend where a page states one (types §3).
///
/// Where the check read a file, types §3 gives a finding the file's name, a line and a column too. A finding of a deployment has no file, line or column, since a deployment gives its documents and its manifests in a request (types §3), and a deployment's are the only findings published yet: those three members join this type in the change that first writes a finding of a file, which is the command line's check. The check's own finding is this one with its place in a file, where it read one; the check states how one becomes the other.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Finding {
    /// A JSON Pointer (RFC 6901) into the document, the manifest or the lock file that the finding is of.
    pub at: Pointer,
    /// One sentence that says what is wrong, and the mend where a page states one.
    pub message: String,
}
