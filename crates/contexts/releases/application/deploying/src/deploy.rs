// SPDX-License-Identifier: Apache-2.0
//! `deploy`: the workflows that a deployment states, judged against what is live in a space and kept as its next deployment (deployments §2, §3, §5, §7; API §7.2).

use std::collections::{BTreeMap, BTreeSet};

use access::Space;
use check::{Parsed, digest, parse};
use deployments::{Given, Kept, Live, Revision, Stated, Unmade};
use graphs::{Digest, WorkflowName};
use kept_deployments::{Deployment, KeptDeployments, NotKept, NotRead};
use releases::{Deploy, DeployReply, Refusal, StatedWorkflow};
use serde_json::{Map, Value};

/// Why `deploy` keeps no deployment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotDeployed {
    /// The deployment is refused, by the first stage that finds a reason (deployments §8).
    Refused(Refusal),
    /// What keeps the deployments did not serve the call.
    Unavailable,
    /// What keeps the deployments cannot read back what it holds, or gave back texts that the domain's `deploy` answers as [`Unmade::KeptAstray`], which says which texts those are; or a text that the use case wrote of a stated object is not read back by the check's parse, or is not found by its digest for a revision that the deployment makes live: a fault of the server's own.
    Unreadable,
}

/// Keeps in `space` the deployment that `body` states, as `kept`'s next one, and returns its number and the changes that it made: each workflow stated by a document or by a revision's digest, judged with the manifests given against what is live (deployments §3), and each revision that it makes live kept with the texts that state it.
///
/// A document and a manifest, given as JSON objects, are written as text and read by the check's parse, as a file is; a revision made live from a document is kept as that text and the texts of the manifests of the kinds that it names, where it is new to the space: where the space keeps a revision of that digest already, it stays as the texts that it was first kept with, since a revision is "kept first where it is new" (deployments §5); and one stated by its digest as the texts that were kept under it. Where another deployment was kept in the space since what is live was read, the deployment is judged again against the space as that one left it (deployments §5).
///
/// # Errors
///
/// [`NotDeployed::Refused`] as the first two stages refuse it; [`NotDeployed::Unavailable`] and [`NotDeployed::Unreadable`] as `kept` answers; and [`NotDeployed::Unreadable`] where the domain's `deploy` answers [`Unmade::KeptAstray`], or a text written of a stated object is not read back, or is not found for a revision made live.
pub async fn deploy(
    kept: &impl KeptDeployments,
    space: &Space,
    body: &Deploy,
) -> Result<DeployReply, NotDeployed> {
    let (given, texts) = given(body).ok_or(NotDeployed::Unreadable)?;
    let asked: BTreeSet<(WorkflowName, Digest)> = (given.stated.iter())
        .filter_map(|stated| match stated {
            Stated::Revision { workflow, revision } => {
                Some((workflow.clone(), revision.parse().ok()?))
            }
            Stated::Document(_) => None,
        })
        .collect();
    loop {
        let live = (kept.live(space).await).map_err(not_read)?;
        let found = (kept.revisions(space, &asked).await).map_err(not_read)?;
        let made = deployments::deploy(&given, &Live::read(&live.revisions), &found).map_err(
            |unmade| match unmade {
                Unmade::Refused(refusal) => NotDeployed::Refused(refusal),
                Unmade::KeptAstray {
                    workflow: _,
                    revision: _,
                } => NotDeployed::Unreadable,
            },
        )?;
        let deployment = Deployment {
            after: live.last,
            live: (made.revisions().iter())
                .map(|revision| keeping(revision, &found, &texts))
                .collect::<Option<_>>()
                .ok_or(NotDeployed::Unreadable)?,
        };
        match kept.keep(space, &deployment).await {
            Ok(number) => {
                return Ok(DeployReply {
                    number,
                    changes: made.changes().to_vec(),
                });
            }
            Err(NotKept::Moved) => {}
            Err(NotKept::Unavailable) => return Err(NotDeployed::Unavailable),
            Err(NotKept::Unreadable) => return Err(NotDeployed::Unreadable),
        }
    }
}

/// The texts that the use case wrote of the objects that a body states, each by the digest of the value that the check's parse read of it: the documents' apart from the manifests', since a revision finds its document's by its graph's digest and each manifest's by that manifest's.
struct Texts {
    /// The text of each document stated, by the digest of its value.
    documents: BTreeMap<Digest, String>,
    /// The text of each manifest given, by its digest.
    manifests: BTreeMap<Digest, String>,
}

/// Returns what `body` gives a deployment, each document and manifest written as text and read by the check's parse; and the texts so written. None where the parse does not read a text so written.
fn given(body: &Deploy) -> Option<(Given, Texts)> {
    let mut documents = BTreeMap::new();
    let stated = (body.workflows.iter())
        .map(|stated| match stated {
            StatedWorkflow::Document { document } => {
                let (text, parsed) = written(document)?;
                documents.insert(digest(parsed.value()), text);
                Some(Stated::Document(parsed))
            }
            StatedWorkflow::Revision { name, revision } => Some(Stated::Revision {
                workflow: name.clone(),
                revision: revision.clone(),
            }),
        })
        .collect::<Option<_>>()?;
    let manifests: Vec<(String, Parsed)> = (body.manifests.iter().flatten())
        .map(written)
        .collect::<Option<_>>()?;
    let texts = Texts {
        documents,
        manifests: (manifests.iter())
            .map(|(text, parsed)| (digest(parsed.value()), text.clone()))
            .collect(),
    };
    Some((
        Given {
            stated,
            manifests: manifests.into_iter().map(|(_, parsed)| parsed).collect(),
        },
        texts,
    ))
}

/// Returns `object` written as text, and that text as the check's parse reads it; none where it does not read it.
fn written(object: &Map<String, Value>) -> Option<(String, Parsed)> {
    let text = serde_json::to_string(object).ok()?;
    let parsed = parse(&text, None).ok()?;
    Some((text, parsed))
}

/// Returns `revision` as it is to be kept: as the texts that were kept under it, where it was stated by its digest and `found` holds it; or as the text written of its document, with the text written of each manifest of the kinds that it names, each from `texts` by its digest. None where a text is not there.
fn keeping(revision: &Revision, found: &[Kept], texts: &Texts) -> Option<Kept> {
    if let Some(kept) = (found.iter())
        .find(|kept| kept.workflow == *revision.workflow() && kept.digest == *revision.digest())
    {
        return Some(kept.clone());
    }
    Some(Kept {
        workflow: revision.workflow().clone(),
        digest: revision.digest().clone(),
        document: texts.documents.get(revision.graph().digest())?.clone(),
        manifests: (revision.graph().manifests().iter())
            .map(|manifest| texts.manifests.get(manifest.digest()).cloned())
            .collect::<Option<_>>()?,
    })
}

/// Returns why no deployment is kept where `kept` read nothing.
const fn not_read(not_read: NotRead) -> NotDeployed {
    match not_read {
        NotRead::Unavailable => NotDeployed::Unavailable,
        NotRead::Unreadable => NotDeployed::Unreadable,
    }
}
