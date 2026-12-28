// SPDX-License-Identifier: Apache-2.0
//! Item 2 of scenario §6: the scenario's document, checked beside the lock file of its own folder (scenario §1, manifest §5).

use check::{Graph, LockFile, Parsed, check, check_lock_file, parse};
use deployments::{NotItsDocument, Revision};
use graphs::Finding;
use pointer::Pointer;
use rehearsals::Unfit;

/// What a scenario is held to beside it, as the rehearsal is handed it: the text of the document that its `document` names, and the lock file of the document's own folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Beside<'t> {
    /// The document's text, or none where the file that `document` names cannot be read.
    pub document: Option<&'t str>,
    /// The text of the lock file of the document's own folder, `kinds.lock.json`, or none where that folder holds none, and so names no kind's manifest.
    pub lock_file: Option<&'t str>,
}

/// Returns the revision of the document that `beside` hands (deployments §1): its checked graph, with the manifests of the kinds that it names, by the digest that both make; or the reason of item 2: `document_unreadable` where it is not handed, and `document_refused`, at `/document`, with the check's findings where the check refuses the document or the lock file: those of parsing each, else those of checking the document beside the lock file.
///
/// # Errors
///
/// The outer error is item 2's reason; the inner, [`NotItsDocument`], is where the revision does not take the graph that the check made of the document that it parsed just now, which no input is known to reach.
pub(super) fn checked(beside: Beside<'_>) -> Result<Result<Revision, NotItsDocument>, Unfit> {
    let at = Pointer::root().key("document");
    let Some(document) = beside.document else {
        return Err(Unfit::DocumentUnreadable { at });
    };
    let refused = |findings: Vec<Finding>| Unfit::DocumentRefused {
        at: at.clone(),
        findings,
    };
    match (parse(document, None), lock_file(beside.lock_file)) {
        (Ok(parsed), Ok(lock_file)) => check(&parsed, &lock_file)
            .map(|graph: Graph| Revision::new(graph, &parsed))
            .map_err(refused),
        (parsed, lock_file) => Err(refused(
            (parsed.err().into_iter().flatten())
                .chain(lock_file.err().into_iter().flatten())
                .collect(),
        )),
    }
}

/// Returns the lock file that `text` holds, checked, or the empty one where there is no text; or the check's findings of it.
fn lock_file(text: Option<&str>) -> Result<LockFile, Vec<Finding>> {
    text.map_or_else(
        || Ok(LockFile::empty()),
        |text| parse(text, None).and_then(|parsed: Parsed| check_lock_file(&parsed)),
    )
}
