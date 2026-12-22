// SPDX-License-Identifier: Apache-2.0
//! An adapter of the port that keeps the deployments of each space in memory, and can be told to keep them with one fault. It stands once, here, and the tests of the port's callers include it by its path, naming the port's crate `kinegraph_kept_deployments`, and access's, deployments', graphs' and releases' `kinegraph_access`, `kinegraph_deployments`, `kinegraph_graphs` and `kinegraph_releases`.

use std::collections::{BTreeMap, BTreeSet};
use std::future::{Future, ready};
use std::num::{NonZeroU8, NonZeroU32};
use std::sync::Mutex;

use kinegraph_access::Space;
use kinegraph_deployments::Kept;
use kinegraph_graphs::{Digest, WorkflowName};
use kinegraph_kept_deployments::{Deployment, KeptDeployments, LiveKept, NotKept, Unavailable};
use kinegraph_releases::Workflow;

/// A fault that the adapter keeps with, each against one clause of the port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    /// It answers that it is unavailable, at every call.
    Unavailable,
    /// It numbers each deployment two after the last.
    Gap,
    /// It keeps each text with its white space trimmed at its ends.
    Trimmed,
    /// It reads back the live revisions in the order in which they were made live.
    InOrderMade,
    /// It keeps a deployment over any number.
    OverAny,
    /// It answers a deployment over a number that is not the last with the next number, and keeps nothing of it.
    Unrefused,
    /// It drops a revision when another of its workflow is made live.
    Dropped,
    /// It keeps a revision again each time it is made live.
    Twice,
    /// It finds a revision under its digest for any workflow.
    AnyWorkflow,
    /// It keeps every space's deployments as one space's.
    OneSpace,
    /// It lists every workflow of a space, whatever it is asked.
    WholeList,
}

/// What it keeps of a space.
#[derive(Default)]
struct InSpace {
    /// The number of the space's last deployment; 0 where none was kept.
    last: u32,
    /// Each revision kept, in the order in which it was first kept.
    revisions: Vec<Kept>,
    /// The digest of each workflow's live revision, by the workflow's name, in the order made live.
    live: Vec<(String, Digest)>,
}

/// An adapter that keeps the deployments of each space in memory, with one fault where it is told one.
#[derive(Default)]
pub(crate) struct Keeping {
    /// The fault that it keeps with, where it has one.
    fault: Option<Fault>,
    /// What it keeps, by space.
    spaces: Mutex<BTreeMap<String, InSpace>>,
}

impl Keeping {
    /// Returns an empty adapter that keeps with `fault`.
    pub(crate) fn with(fault: Fault) -> Self {
        Self {
            fault: Some(fault),
            ..Self::default()
        }
    }

    /// Returns what `answer` gives of the kept state of `space`, or [`Unavailable`] where it keeps with that fault.
    fn reading<T>(
        &self,
        space: &Space,
        answer: impl FnOnce(&mut InSpace, Option<Fault>) -> T,
    ) -> Result<T, Unavailable> {
        if self.fault == Some(Fault::Unavailable) {
            return Err(Unavailable);
        }
        let key = if self.fault == Some(Fault::OneSpace) {
            String::new()
        } else {
            space.as_str().to_owned()
        };
        let mut spaces = self.spaces.lock().unwrap();
        Ok(answer(spaces.entry(key).or_default(), self.fault))
    }
}

impl KeptDeployments for Keeping {
    fn live(&self, space: &Space) -> impl Future<Output = Result<LiveKept, Unavailable>> + Send {
        ready(self.reading(space, |kept, fault| {
            let mut live = kept.live.clone();
            if fault != Some(Fault::InOrderMade) {
                live.sort();
            }
            LiveKept {
                last: NonZeroU32::new(kept.last),
                revisions: (live.iter())
                    .filter_map(|(workflow, digest)| found(kept, workflow, digest, fault).next())
                    .collect(),
            }
        }))
    }

    fn revisions(
        &self,
        space: &Space,
        asked: &BTreeSet<(WorkflowName, Digest)>,
    ) -> impl Future<Output = Result<Vec<Kept>, Unavailable>> + Send {
        ready(self.reading(space, |kept, fault| {
            (asked.iter())
                .flat_map(|(workflow, digest)| found(kept, &workflow.0, digest, fault))
                .collect()
        }))
    }

    fn workflows(
        &self,
        space: &Space,
        after: Option<&WorkflowName>,
        limit: NonZeroU8,
    ) -> impl Future<Output = Result<Vec<Workflow>, Unavailable>> + Send {
        ready(self.reading(space, |kept, fault| {
            let mut live = kept.live.clone();
            live.sort();
            let whole = fault == Some(Fault::WholeList);
            (live.into_iter())
                .filter(|(workflow, _)| whole || after.is_none_or(|after| *workflow > after.0))
                .take(if whole {
                    usize::MAX
                } else {
                    usize::from(limit.get())
                })
                .map(|(workflow, digest)| Workflow {
                    name: WorkflowName(workflow),
                    revision: Some(digest),
                })
                .collect()
        }))
    }

    fn keep(
        &self,
        space: &Space,
        deployment: &Deployment,
    ) -> impl Future<Output = Result<NonZeroU32, NotKept>> + Send {
        let kept = self.reading(space, |kept, fault| {
            let after = deployment.after.map_or(0, NonZeroU32::get);
            if after != kept.last && fault == Some(Fault::Unrefused) {
                return Ok(NonZeroU32::MIN.saturating_add(kept.last));
            }
            if after != kept.last && fault != Some(Fault::OverAny) {
                return Err(NotKept::Moved);
            }
            for made in &deployment.live {
                keep_one(kept, made, fault);
            }
            kept.last += if fault == Some(Fault::Gap) { 2 } else { 1 };
            Ok(NonZeroU32::new(kept.last).unwrap())
        });
        ready(kept.unwrap_or(Err(NotKept::Unavailable)))
    }
}

/// Keeps `made` in `kept`, where it is not kept yet, and makes it its workflow's live one.
fn keep_one(kept: &mut InSpace, made: &Kept, fault: Option<Fault>) {
    let mut made = made.clone();
    if fault == Some(Fault::Trimmed) {
        made.document = made.document.trim().to_owned();
        made.manifests = made
            .manifests
            .iter()
            .map(|text| text.trim().to_owned())
            .collect();
    }
    let workflow = &made.workflow.0;
    if fault == Some(Fault::Dropped) {
        kept.revisions
            .retain(|other| other.workflow != made.workflow);
    }
    if fault == Some(Fault::Twice) || found(kept, workflow, &made.digest, None).next().is_none() {
        kept.revisions.push(made.clone());
    }
    kept.live.retain(|(other, _)| other != workflow);
    kept.live.push((workflow.clone(), made.digest));
}

/// Returns each revision kept in `kept` under `digest` of the workflow `workflow`, or of any workflow where it keeps with that fault.
fn found<'k>(
    kept: &'k InSpace,
    workflow: &'k str,
    digest: &'k Digest,
    fault: Option<Fault>,
) -> impl Iterator<Item = Kept> + 'k {
    (kept.revisions.iter())
        .filter(move |revision| {
            revision.digest == *digest
                && (fault == Some(Fault::AnyWorkflow) || revision.workflow.0 == workflow)
        })
        .cloned()
}
