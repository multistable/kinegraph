// SPDX-License-Identifier: Apache-2.0
//! `revision`: one revision of a workflow, by its digest, read whole as it was kept (deployments §1, API §7.2).

use std::collections::BTreeSet;

use access::Space;
use check::parse;
use kept_deployments::{KeptDeployments, NotRead};
use releases::{RevisionBody, RevisionReply};
use serde_json::{Map, Value};

/// Why `revision` answers no revision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAnswered {
    /// No revision of the workflow is kept under the digest: the calls answer `not_found` (API §4).
    NotFound,
    /// What keeps the deployments did not serve the call: the calls answer `unavailable` (API §4).
    Unavailable,
    /// What keeps the deployments cannot read back what it holds, or a text that it gave back is no JSON object: a fault of the server's own, which the calls answer `internal_error` (API §4).
    Unreadable,
}

/// Returns the revision of `body`'s workflow kept in `space` under `body`'s digest, as `kept` keeps it: its document, and each of its manifests in the order kept, each read from its text as a JSON object. Nothing of it is checked: a revision is named by what it holds, so a caller can work its digest out.
///
/// # Errors
///
/// [`NotAnswered::NotFound`] where `kept` keeps no revision of the workflow under the digest; [`NotAnswered::Unreadable`] where a text that it gives back is no JSON object; and [`NotAnswered::Unavailable`] and [`NotAnswered::Unreadable`] as `kept` answers.
pub async fn revision(
    kept: &impl KeptDeployments,
    space: &Space,
    body: &RevisionBody,
) -> Result<RevisionReply, NotAnswered> {
    let asked = BTreeSet::from([(body.workflow.clone(), body.revision.clone())]);
    let found = (kept.revisions(space, &asked).await).map_err(|not_read| match not_read {
        NotRead::Unavailable => NotAnswered::Unavailable,
        NotRead::Unreadable => NotAnswered::Unreadable,
    })?;
    // The port finds a revision for its own workflow alone, under the digest asked.
    let revision = found.into_iter().next().ok_or(NotAnswered::NotFound)?;
    Ok(RevisionReply {
        document: object(&revision.document)?,
        manifests: (revision.manifests.iter())
            .map(|manifest| object(manifest))
            .collect::<Result<_, _>>()?,
    })
}

/// Returns the JSON object that `text` holds, read as the check reads a file.
///
/// # Errors
///
/// [`NotAnswered::Unreadable`] where `text` holds no JSON object.
fn object(text: &str) -> Result<Map<String, Value>, NotAnswered> {
    let parsed = parse(text, None).map_err(|_| NotAnswered::Unreadable)?;
    match parsed.value() {
        Value::Object(object) => Ok(object.clone()),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
            Err(NotAnswered::Unreadable)
        }
    }
}
