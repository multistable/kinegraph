// SPDX-License-Identifier: Apache-2.0
//! A finding: one thing that the check finds wrong, as it reports one (types §3).

use pointer::Pointer;
use schemars::JsonSchema;
use serde::Serialize;

/// One thing that the check finds wrong in a document, a manifest or a lock file, as it reports one: `at`, a JSON Pointer (RFC 6901) into what it is of, and `message`, one sentence that says what is wrong, and the mend where a page states one (types §3).
///
/// The check's own finding is this one with its place in a file, `file`, `line` and `column`, where it read one. A finding of a deployment has no such place, since a deployment gives its documents and its manifests in a request (types §3, deployments §2).
// The check crate is to state how its finding becomes this one, in a change of its own before any writer of a refusal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Finding {
    /// A JSON Pointer (RFC 6901) into the document, the manifest or the lock file that the finding is of.
    pub at: Pointer,
    /// One sentence that says what is wrong, and the mend where a page states one.
    pub message: String,
}
