// SPDX-License-Identifier: Apache-2.0
//! What a deployment refuses, by its first two stages: what it was given, and each document alone (deployments §3, §8); and what it makes, where neither refuses it.
//!
//! The first stage, `given`, finds in the order of deployments §8: each name that two workflows stated have (`name_twice`), each by its name; each workflow stated with a digest that is not written as §1 says, or that names no revision kept of it (`digest_unknown`), by the workflows' names; each kind and version of which a manifest is given that is kinegraph's own, that no document given names, or of which one was given before (`manifest_unasked`), once each, where its first such manifest is given; and each finding of a manifest that the check refuses (`manifest_refused`), in the order in which the manifests are given and then as the check orders its findings. A manifest that item 3 refuses is not judged again, and of two of one kind and version, the first is judged. This build reads no `node_kinds`: a document names here the kind of each of its nodes alone, so a manifest of a kind that a node lists only in the field that its kind's manifest marks `node_kinds` is `manifest_unasked` until the check takes a process.
//!
//! The second stage, `alone`, comes only where the first found nothing. It checks each document stated beside the manifests given, and the document of each revision stated by its digest beside that revision's own; each finding is `document_refused`, by the workflows' names, a document whose name cannot be read after those that have one, in the order given. A kept revision is parsed again from its texts: a document that the parse refuses now is `document_refused` with the parse's findings, and a kept manifest that the parse or the check refuses now is left out of its revision's lock file, so the document is refused at the node that names its kind.
//!
//! `placeholder` is not found in this build: the check refuses a node of `placeholder` as not checked, so a document that holds one is `document_refused`. It gets its own case where the check takes a placeholder. The third stage, `together`, is not judged: the check refuses at `alone` every node whose work it judges, a call, `on_call` and a trigger with a slug, so no revision that a deployment leaves holds one; each such kind gets its case where the check takes it.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

use check::{LockFile, Manifest, ManifestFindings, Parsed, check, check_manifest, named, parse};
use graphs::{Digest, Finding, KindAndVersion, WorkflowName};
use releases::{AloneReason, GivenReason, Refusal};

use crate::{Live, Made, Revision, make};

/// What a deployment is given (deployments §2): the workflows that it states, and the manifests of the kinds that its documents name, each as the check parsed it.
#[derive(Clone, Debug, PartialEq)]
pub struct Given {
    /// The workflows that it states, in the order given.
    pub stated: Vec<Stated>,
    /// The manifests, in the order given.
    pub manifests: Vec<Parsed>,
}

/// A workflow that a deployment states, in one of two ways (deployments §2).
#[derive(Clone, Debug, PartialEq)]
pub enum Stated {
    /// By a document, as the check parsed it.
    Document(Parsed),
    /// By a workflow's name with the digest of a revision that the workflow already has.
    Revision {
        /// The workflow's name.
        workflow: WorkflowName,
        /// The revision's digest, as text: one not written as deployments §1 says is `digest_unknown`.
        revision: String,
    },
}

/// A revision of a workflow as it is kept, a live one or one found by its digest for a workflow stated so: its document and its manifests, each as the text that was kept (deployments §1, §5). The second stage parses and checks again one stated by its digest, and refuses there what today's build does not take; a live one is read only where a revision stated replaces it, by [`make`](crate::make), held to its digest and checked by nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// The workflow's name.
    pub workflow: WorkflowName,
    /// The digest that the revision is kept by.
    pub digest: Digest,
    /// Its document's text.
    pub document: String,
    /// Its manifests' texts: one for each kind that its document names and that is not kinegraph's own, and no other, since its digest is made of those (deployments §1). Whoever keeps a revision keeps it so: texts that make another digest are kept astray.
    pub manifests: Vec<String>,
}

/// Why a deployment makes nothing: it is refused, or what keeps the revisions gave back texts that are not those of the revision that they were kept as, one stated by its digest or a live one that a revision stated replaces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unmade {
    /// The deployment is refused, by the first stage that finds a reason (deployments §8): the person who deploys can mend it.
    Refused(Refusal),
    /// The texts given back as the revision kept under `revision` of `workflow` are not that revision's. Of one stated by its digest, at the second stage: a document that parses and does not name `workflow`, by another name or none readable, or texts that pass the check and make another digest. Of a live one that a revision stated replaces, once both stages have passed: texts that cannot be read for what differs, or that make another digest, which [`make`](crate::make) works out with no check. It is no reason of deployments §8, since the person who deploys cannot mend it: it is a fault of the server's own, which the caller answers as `internal_error` (API §4), and never as `unavailable`, which says that asking again may help.
    KeptAstray {
        /// The workflow of the revision kept.
        workflow: WorkflowName,
        /// The digest that it was kept under.
        revision: Digest,
    },
}

/// A workflow stated that the first stage found: by its document, or kept.
enum Found<'g> {
    /// Stated by a document.
    Document(&'g Parsed),
    /// Stated by a digest, which names this revision kept.
    Kept(&'g Kept),
}

/// Returns what a deployment given `given` makes over `live`, or why it makes nothing: the first stage that finds a reason, with every reason that it found (deployments §3, §8), or a revision kept astray. `kept` holds the revision kept under each digest that `given` states, where there is one.
///
/// # Errors
///
/// [`Unmade::Refused`] with [`Refusal::Given`] where the first stage finds a reason, and with [`Refusal::Alone`] where the second does; never with [`Refusal::Together`], which this build does not judge. [`Unmade::KeptAstray`] where, at the second stage, the texts of a revision stated by its digest hold a document that parses and does not name the workflow stated, by another name or none readable, or pass the check and make a revision of another digest; it is answered before any reason of that stage. A digest is made only of texts that pass the check, so of texts that it refuses only the name is compared. And [`Unmade::KeptAstray`] where, once both stages have passed, a live revision that a revision stated replaces was kept astray, as [`make`] says.
pub fn deploy(given: &Given, live: &Live, kept: &[Kept]) -> Result<Made, Unmade> {
    let (lock_file, found) =
        first(given, kept).map_err(|reasons| Unmade::Refused(Refusal::Given { reasons }))?;
    let revisions = alone(&lock_file, &found)?;
    make(live, revisions)
}

/// Returns the lock file of the manifests given and each workflow stated, found; or every reason of the first stage, in the order of deployments §8.
fn first<'g>(
    given: &'g Given,
    kept: &'g [Kept],
) -> Result<(LockFile, Vec<Found<'g>>), Vec<GivenReason>> {
    let mut reasons = name_twice(given);
    let mut found = Vec::new();
    let mut unknown = Vec::new();
    for stated in &given.stated {
        match stated {
            Stated::Document(document) => found.push(Found::Document(document)),
            Stated::Revision { workflow, revision } => {
                let digest = Digest::from_str(revision).ok();
                let revision = (kept.iter()).find(|kept| {
                    kept.workflow == *workflow && Some(&kept.digest) == digest.as_ref()
                });
                match revision {
                    Some(revision) => found.push(Found::Kept(revision)),
                    None => unknown.push(workflow.clone()),
                }
            }
        }
    }
    unknown.sort_by(|one, other| one.as_str().cmp(other.as_str()));
    reasons.extend(
        (unknown.into_iter()).map(|workflow| GivenReason::DigestUnknown {
            workflows: vec![workflow],
        }),
    );
    let (manifests, unasked, refused) = manifests(given);
    reasons.extend(unasked);
    reasons.extend(refused);
    if !reasons.is_empty() {
        return Err(reasons);
    }
    // `manifests` has taken each kind and version once, so `LockFile::of` finds no two of one,
    // and this refusal is never made; it is written only because `LockFile::of` may refuse.
    LockFile::of(manifests)
        .map(|lock_file| (lock_file, found))
        .map_err(|twice| {
            (twice.into_iter())
                .map(|kind| GivenReason::ManifestUnasked {
                    workflows: Vec::new(),
                    kind,
                })
                .collect()
        })
}

/// Returns `name_twice` for each name that two of the workflows stated have, by the names, as text: a document's name where it can be read, and the name stated with a digest.
fn name_twice(given: &Given) -> Vec<GivenReason> {
    let mut counted: BTreeMap<String, (WorkflowName, usize)> = BTreeMap::new();
    for stated in &given.stated {
        let name = match stated {
            Stated::Document(document) => named(document).name().cloned(),
            Stated::Revision {
                workflow,
                revision: _,
            } => Some(workflow.clone()),
        };
        if let Some(name) = name {
            counted
                .entry(name.as_str().to_owned())
                .or_insert((name, 0))
                .1 += 1;
        }
    }
    (counted.into_values())
        .filter(|(_, count)| *count > 1)
        .map(|(name, _)| GivenReason::NameTwice {
            workflows: vec![name],
        })
        .collect()
}

/// Returns the manifests that the check takes and that are asked for, each kind and version once; `manifest_unasked` for each kind and version that is kinegraph's own, that no document given names, or of which a manifest was given before, once each, where the first manifest that is unasked of it is given; and `manifest_refused` for each finding of every other manifest, in the order given.
fn manifests(given: &Given) -> (Vec<Manifest>, Vec<GivenReason>, Vec<GivenReason>) {
    let asked: BTreeSet<String> = (given.stated.iter())
        .filter_map(|stated| match stated {
            Stated::Document(document) => Some(named(document)),
            Stated::Revision {
                workflow: _,
                revision: _,
            } => None,
        })
        .flat_map(|named| {
            named
                .kinds()
                .iter()
                .map(|kind| kind.0.clone())
                .collect::<Vec<_>>()
        })
        .collect();
    let (mut seen, mut told) = (BTreeSet::new(), BTreeSet::new());
    let (mut taken, mut unasked, mut refused) = (Vec::new(), Vec::new(), Vec::new());
    for parsed in &given.manifests {
        let judged = check_manifest(parsed);
        let kind: Option<KindAndVersion> = match &judged {
            Ok(manifest) => Some(manifest.kind_and_version()),
            Err(findings) => findings.kind.clone(),
        };
        if let Some(kind) = kind {
            let again = !seen.insert(kind.0.clone());
            if again || kind.kind().is_own() || !asked.contains(&kind.0) {
                if told.insert(kind.0.clone()) {
                    unasked.push(GivenReason::ManifestUnasked {
                        workflows: Vec::new(),
                        kind,
                    });
                }
                continue;
            }
        }
        match judged {
            Ok(manifest) => taken.push(manifest),
            Err(ManifestFindings { kind, findings }) => {
                refused.extend(
                    findings
                        .into_iter()
                        .map(|finding| GivenReason::ManifestRefused {
                            workflows: Vec::new(),
                            kind: kind.clone(),
                            finding: unplaced(finding),
                        }),
                );
            }
        }
    }
    (taken, unasked, refused)
}

/// Returns `finding` as a deployment's: where and what, with no file, line or column, since a deployment gives its documents and its manifests in a request, whatever text the check read them from (types §3, deployments §2).
fn unplaced(finding: Finding) -> Finding {
    Finding {
        location: None,
        ..finding
    }
}

/// Returns the revision of each workflow found, its document checked beside `lock_file`, or a kept revision's beside its own manifests; or `document_refused` for each finding, by the workflows' names, those that name none after, in the order given; or that a kept revision was kept astray: where its document parses and does not name its workflow, by another name or none readable, before it is checked, or where its texts pass the check and make another digest.
fn alone(lock_file: &LockFile, found: &[Found<'_>]) -> Result<Vec<Revision>, Unmade> {
    let mut revisions = Vec::new();
    let mut refused: Vec<(Option<WorkflowName>, Vec<AloneReason>)> = Vec::new();
    for found in found {
        let (document, own, workflow) = match found {
            Found::Document(document) => (
                Ok(Cow::Borrowed(*document)),
                None,
                named(document).name().cloned(),
            ),
            Found::Kept(kept) => {
                let document = parse(&kept.document, None);
                if let Ok(document) = &document
                    && named(document).name() != Some(&kept.workflow)
                {
                    return Err(astray(kept));
                }
                (
                    document.map(Cow::Owned),
                    Some(kept_lock_file(kept)),
                    Some(kept.workflow.clone()),
                )
            }
        };
        let checked = document.and_then(|document| {
            check(&document, own.as_ref().unwrap_or(lock_file))
                .map(|graph| Revision::checked(graph, &document))
        });
        match checked {
            Ok(revision) => {
                if let Found::Kept(kept) = found
                    && *revision.digest() != kept.digest
                {
                    return Err(astray(kept));
                }
                revisions.push(revision);
            }
            Err(findings) => {
                let reasons = (findings.into_iter())
                    .map(|finding| AloneReason::DocumentRefused {
                        workflows: workflow.iter().cloned().collect(),
                        finding: unplaced(finding),
                    })
                    .collect();
                refused.push((workflow, reasons));
            }
        }
    }
    if refused.is_empty() {
        return Ok(revisions);
    }
    refused.sort_by(|(one, _), (other, _)| match (one, other) {
        (Some(one), Some(other)) => one.as_str().cmp(other.as_str()),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    });
    Err(Unmade::Refused(Refusal::Alone {
        reasons: refused
            .into_iter()
            .flat_map(|(_, reasons)| reasons)
            .collect(),
    }))
}

/// Returns that `kept` was kept astray.
pub(crate) fn astray(kept: &Kept) -> Unmade {
    Unmade::KeptAstray {
        workflow: kept.workflow.clone(),
        revision: kept.digest.clone(),
    }
}

/// Returns the lock file of a kept revision's manifests that the check parses and takes now.
fn kept_lock_file(kept: &Kept) -> LockFile {
    let taken = (kept.manifests.iter())
        .filter_map(|manifest| parse(manifest, None).ok())
        .filter_map(|manifest| check_manifest(&manifest).ok());
    // A kept revision holds each kind and version once, since its `kinds` is an object
    // (deployments §1), so `LockFile::of` refuses none of a revision that was kept. Were it to,
    // the empty lock file stands, and the document is refused at each kind that it names.
    LockFile::of(taken).unwrap_or_else(|_| LockFile::empty())
}
