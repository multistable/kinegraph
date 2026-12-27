// SPDX-License-Identifier: Apache-2.0
//! An adapter of the port that keeps the deployments of each space in memory, and can be told to keep them with one fault; [`Keeping::deploy`] keeps a deployment over a space's last, as the tests of the port's callers arrange what is live. It stands once, here, and the tests of the port's callers include it by its path, naming the port's crate `kinegraph_kept_deployments`, access's, deployments', graphs' and releases' `kinegraph_access`, `kinegraph_deployments`, `kinegraph_graphs` and `kinegraph_releases`, and at-once's `at_once`.

use std::collections::{BTreeMap, BTreeSet};
use std::future::{Future, ready};
use std::num::{NonZeroU8, NonZeroU32};
use std::sync::Mutex;

use kinegraph_access::Space;
use kinegraph_deployments::Kept;
use kinegraph_graphs::{Digest, Instant, WorkflowName};
use kinegraph_kept_deployments::{Deployment, KeptDeployments, LiveKept, NotKept, NotRead};
use kinegraph_releases::{Change, Labels, Workflow};

/// A fault that the adapter keeps with, each against one clause of the port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    /// It answers that it is unavailable, at every call.
    Unavailable,
    /// It answers that what it keeps cannot be read, at every call.
    Unreadable,
    /// It answers that it is unavailable at every keep, and reads as it should.
    KeepUnavailable,
    /// It answers that what a keep reads cannot be read, at every keep, and reads as it should.
    KeepUnreadable,
    /// It answers a space in which nothing was kept as one whose last deployment is numbered 1.
    NeverEmpty,
    /// It numbers each deployment two after the last.
    Gap,
    /// It keeps each text with its white space trimmed at its ends.
    Trimmed,
    /// It keeps each text with its byte order mark taken off and each carriage return before a line feed dropped.
    Normalised,
    /// It reads back the live revisions in the order in which they were made live.
    InOrderMade,
    /// It orders names as a collation does that skips `-`, in `live` and in `workflows`.
    HyphenSkipped,
    /// It keeps a deployment over any number.
    OverAny,
    /// It answers a deployment over a number that is not the last with the next number, and keeps nothing of it.
    Unrefused,
    /// It answers a deployment over a number that is not the last as moved, and keeps its revisions.
    MovedButKept,
    /// It refuses a deployment only over a number below the last, and keeps one over a number ahead.
    AheadTaken,
    /// It drops a revision when another of its workflow is made live.
    Dropped,
    /// It keeps a revision again each time it is made live.
    Twice,
    /// It keeps the texts given last of a revision made live again.
    Replaced,
    /// It finds a revision under its digest for any workflow.
    AnyWorkflow,
    /// It keeps every space's deployments as one space's.
    OneSpace,
    /// It numbers the deployments of every space from one counter.
    OneCounter,
    /// It lists every workflow of a space, whatever it is asked.
    WholeList,
    /// It lists the workflows as a collation does that skips `-`, and reads back `live` in byte order.
    ListHyphenSkipped,
    /// It lists from the start where `after` names no workflow of the space.
    AfterUnknown,
    /// It answers the live revision of a workflow by the digest of the revision of it kept last.
    LiveOfLastKept,
    /// It answers the live revision of a workflow by the digest of the revision of it kept first.
    LiveOfFirstKept,
    /// It answers the live revision of a workflow by that of the first live workflow whose name begins with the one asked.
    LiveOfBeginning,
    /// It answers the live revision of a workflow by that of the first space, in the order of their names, in which the workflow has one.
    LiveOfAnySpace,
    /// It answers that no workflow has a live revision.
    LiveOfNone,
    /// It leaves the live revision of a retired workflow live.
    RetiredStaysLive,
    /// It lists the live workflows alone, a retired one not among them.
    RetiredUnlisted,
    /// It drops the revisions of a workflow that it retires.
    RetiredDropped,
    /// It keeps evidence of no member as no evidence.
    EmptyEvidenceDropped,
    /// It keeps no label.
    LabelsDropped,
    /// It keeps the nodes that differ in a change of `changed` in the other order.
    DiffersReversed,
    /// It reads a deployment back by its number from the first space, in the order of their names, that kept one of that number.
    WholeOfAnySpace,
    /// It answers a number past the space's last with its last deployment.
    PastLastAnswered,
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
    /// Each deployment kept, as it is read back, in the order of their numbers.
    deployments: Vec<kinegraph_releases::Deployment>,
}

/// An adapter that keeps the deployments of each space in memory, with one fault where it is told one.
#[derive(Default)]
pub(crate) struct Keeping {
    /// The fault that it keeps with, where it has one.
    fault: Option<Fault>,
    /// What it keeps, by space.
    spaces: Mutex<BTreeMap<String, InSpace>>,
    /// How many deployments it kept, in every space.
    counted: Mutex<u32>,
}

impl Keeping {
    /// Returns an empty adapter that keeps with `fault`.
    pub(crate) fn with(fault: Fault) -> Self {
        Self {
            fault: Some(fault),
            ..Self::default()
        }
    }

    /// Keeps in `space` a deployment over the space's last that makes `revisions` live, as they are and unchecked, each as its workflow added: one made by `dev`, that does not prune and is given no label and no evidence.
    ///
    /// # Panics
    ///
    /// Where the adapter does not answer at once, or does not keep it, as one with a fault may not: a test that arranges what is live fails there.
    pub(crate) fn deploy(&self, space: &Space, revisions: &[Kept]) {
        let after = at_once::at_once(self.live(space)).unwrap().unwrap().last;
        let deployment = Deployment {
            after,
            made_by: "dev".to_owned(),
            made_at: "2026-12-27T09:30:00Z".parse::<Instant>().unwrap(),
            prune: false,
            labels: Labels::default(),
            evidence: None,
            live: revisions.to_vec(),
            changes: (revisions.iter())
                .map(|kept| Change::Added {
                    workflow: kept.workflow.clone(),
                    revision: kept.digest.clone(),
                })
                .collect(),
        };
        at_once::at_once(self.keep(space, &deployment))
            .unwrap()
            .unwrap();
    }

    /// Returns whether it keeps with `fault`.
    fn has(&self, fault: Fault) -> bool {
        self.fault == Some(fault)
    }

    /// Returns what `answer` gives of the kept state of `space`, or [`NotRead::Unavailable`] or [`NotRead::Unreadable`] where it keeps with that fault.
    fn reading<T>(
        &self,
        space: &Space,
        answer: impl FnOnce(&mut InSpace) -> T,
    ) -> Result<T, NotRead> {
        if self.has(Fault::Unavailable) {
            return Err(NotRead::Unavailable);
        }
        if self.has(Fault::Unreadable) {
            return Err(NotRead::Unreadable);
        }
        let key = if self.has(Fault::OneSpace) {
            String::new()
        } else {
            space.as_str().to_owned()
        };
        let mut spaces = self.spaces.lock().unwrap();
        Ok(answer(spaces.entry(key).or_default()))
    }

    /// Returns whether it keeps with any of `faults`.
    fn has_any(&self, faults: &[Fault]) -> bool {
        faults.iter().any(|&fault| self.has(fault))
    }

    /// Returns the live workflows of `kept`, each by its name with its live digest, in the order of their names: with `-` skipped where it keeps with one of `skipping`, else by their bytes.
    fn ordered(&self, kept: &InSpace, skipping: &[Fault]) -> Vec<(String, Digest)> {
        let mut live = kept.live.clone();
        if self.has_any(skipping) {
            live.sort_by_key(|(name, _)| name.replace('-', ""));
        } else {
            live.sort();
        }
        live
    }

    /// Keeps `deployment` in `kept`, where its `after` passes, and returns its number.
    fn kept(&self, kept: &mut InSpace, deployment: &Deployment) -> Result<NonZeroU32, NotKept> {
        let after = deployment.after.map_or(0, NonZeroU32::get);
        if after != kept.last {
            if self.has(Fault::Unrefused) {
                return Ok(NonZeroU32::MIN.saturating_add(kept.last));
            }
            if self.has(Fault::MovedButKept) {
                kept.revisions.extend(deployment.live.iter().cloned());
                return Err(NotKept::Moved);
            }
            let ahead = self.has(Fault::AheadTaken) && after > kept.last;
            if !(self.has(Fault::OverAny) || ahead) {
                return Err(NotKept::Moved);
            }
        }
        for made in &deployment.live {
            self.keep_one(kept, made);
        }
        for change in &deployment.changes {
            if let Change::Retired { workflow } = change {
                self.retire(kept, workflow);
            }
        }
        let mut counted = self.counted.lock().unwrap();
        *counted += 1;
        kept.last = if self.has(Fault::OneCounter) {
            *counted
        } else {
            kept.last + if self.has(Fault::Gap) { 2 } else { 1 }
        };
        let number = NonZeroU32::new(kept.last).unwrap();
        kept.deployments.push(self.whole(deployment, number));
        Ok(number)
    }

    /// Makes `workflow` have no live revision in `kept`, its revisions kept still, or as it keeps with a fault.
    fn retire(&self, kept: &mut InSpace, workflow: &WorkflowName) {
        if self.has(Fault::RetiredStaysLive) {
            return;
        }
        kept.live.retain(|(live, _)| live != workflow.as_str());
        if self.has(Fault::RetiredDropped) {
            kept.revisions
                .retain(|revision| revision.workflow != *workflow);
        }
    }

    /// Returns `deployment` as it is read back under `number`, or as it keeps it with a fault.
    fn whole(&self, deployment: &Deployment, number: NonZeroU32) -> kinegraph_releases::Deployment {
        let empty = deployment
            .evidence
            .as_ref()
            .is_some_and(serde_json::Map::is_empty);
        kinegraph_releases::Deployment {
            number,
            made_by: deployment.made_by.clone(),
            made_at: deployment.made_at,
            prune: deployment.prune,
            labels: if self.has(Fault::LabelsDropped) {
                Labels::default()
            } else {
                deployment.labels.clone()
            },
            evidence: if self.has(Fault::EmptyEvidenceDropped) && empty {
                None
            } else {
                deployment.evidence.clone()
            },
            changes: (deployment.changes.iter().cloned())
                .map(|change| self.differing(change))
                .collect(),
        }
    }

    /// Returns `change` as it keeps it: as it is given, or, where it keeps with that fault, with the nodes that differ in it reversed.
    fn differing(&self, mut change: Change) -> Change {
        if self.has(Fault::DiffersReversed)
            && let Change::Changed {
                workflow: _,
                revision: _,
                differs,
            } = &mut change
        {
            differs.nodes.reverse();
        }
        change
    }

    /// Keeps `made` in `kept`, where it is not kept yet, and makes it its workflow's live one.
    fn keep_one(&self, kept: &mut InSpace, made: &Kept) {
        let mut made = made.clone();
        if self.has(Fault::Trimmed) {
            made.document = made.document.trim().to_owned();
            made.manifests = made
                .manifests
                .iter()
                .map(|text| text.trim().to_owned())
                .collect();
        }
        if self.has(Fault::Normalised) {
            let normal = |text: &str| text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
            made.document = normal(&made.document);
            made.manifests = made.manifests.iter().map(|text| normal(text)).collect();
        }
        let workflow = made.workflow.as_str().to_owned();
        if self.has(Fault::Dropped) {
            kept.revisions
                .retain(|other| other.workflow != made.workflow);
        }
        if self.has(Fault::Replaced) {
            kept.revisions
                .retain(|other| (&other.workflow, &other.digest) != (&made.workflow, &made.digest));
        }
        if self.has(Fault::Twice) || self.found(kept, &workflow, &made.digest).is_empty() {
            kept.revisions.push(made.clone());
        }
        kept.live.retain(|(other, _)| *other != workflow);
        kept.live.push((workflow, made.digest));
    }

    /// Returns each revision kept in `kept` under `digest` of the workflow `workflow`, or of any workflow where it keeps with that fault.
    fn found(&self, kept: &InSpace, workflow: &str, digest: &Digest) -> Vec<Kept> {
        let any = self.has(Fault::AnyWorkflow);
        (kept.revisions.iter())
            .filter(|revision| {
                revision.digest == *digest && (any || revision.workflow.as_str() == workflow)
            })
            .cloned()
            .collect()
    }
}

impl KeptDeployments for Keeping {
    fn live(&self, space: &Space) -> impl Future<Output = Result<LiveKept, NotRead>> + Send {
        ready(self.reading(space, |kept| {
            let live = if self.has(Fault::InOrderMade) {
                kept.live.clone()
            } else {
                self.ordered(kept, &[Fault::HyphenSkipped])
            };
            let first = self.has(Fault::NeverEmpty).then_some(NonZeroU32::MIN);
            LiveKept {
                last: NonZeroU32::new(kept.last).or(first),
                revisions: (live.iter())
                    .filter_map(|(workflow, digest)| {
                        self.found(kept, workflow, digest).into_iter().next()
                    })
                    .collect(),
            }
        }))
    }

    fn revisions(
        &self,
        space: &Space,
        asked: &BTreeSet<(WorkflowName, Digest)>,
    ) -> impl Future<Output = Result<Vec<Kept>, NotRead>> + Send {
        ready(self.reading(space, |kept| {
            (asked.iter())
                .flat_map(|(workflow, digest)| self.found(kept, workflow.as_str(), digest))
                .collect()
        }))
    }

    fn workflows(
        &self,
        space: &Space,
        after: Option<&WorkflowName>,
        limit: NonZeroU8,
    ) -> impl Future<Output = Result<Vec<Workflow>, NotRead>> + Send {
        ready(self.reading(space, |kept| {
            let skipping = [Fault::HyphenSkipped, Fault::ListHyphenSkipped];
            let skipped = self.has_any(&skipping);
            let mut live: Vec<(String, Option<Digest>)> = (self.ordered(kept, &skipping))
                .into_iter()
                .map(|(name, digest)| (name, Some(digest)))
                .collect();
            if !self.has(Fault::RetiredUnlisted) {
                let retired: BTreeSet<String> = (kept.revisions.iter())
                    .map(|revision| revision.workflow.as_str().to_owned())
                    .filter(|name| live.iter().all(|(live, _)| live != name))
                    .collect();
                live.extend(retired.into_iter().map(|name| (name, None)));
                if skipped {
                    live.sort_by_key(|(name, _)| name.replace('-', ""));
                } else {
                    live.sort();
                }
            }
            let whole = self.has(Fault::WholeList);
            let known =
                after.is_none_or(|after| live.iter().any(|(name, _)| *name == after.as_str()));
            let from = if whole || (self.has(Fault::AfterUnknown) && !known) {
                None
            } else {
                after
            };
            let key = |name: &str| {
                if skipped {
                    name.replace('-', "")
                } else {
                    name.to_owned()
                }
            };
            (live.into_iter())
                .filter(|(workflow, _)| {
                    from.is_none_or(|after| key(workflow) > key(after.as_str()))
                })
                .take(if whole {
                    usize::MAX
                } else {
                    usize::from(limit.get())
                })
                .map(|(workflow, digest)| Workflow {
                    name: WorkflowName::written(&workflow).unwrap(),
                    revision: digest,
                })
                .collect()
        }))
    }

    fn live_of(
        &self,
        space: &Space,
        workflow: &WorkflowName,
    ) -> impl Future<Output = Result<Option<Digest>, NotRead>> + Send {
        let name = workflow.as_str();
        if self.has(Fault::LiveOfAnySpace) {
            let spaces = self.spaces.lock().unwrap();
            return ready(Ok((spaces.values().flat_map(|kept| &kept.live))
                .find(|(live, _)| live == name)
                .map(|(_, digest)| digest.clone())));
        }
        ready(self.reading(space, |kept| {
            if self.has(Fault::LiveOfNone) {
                return None;
            }
            if self.has(Fault::LiveOfLastKept) {
                return (kept.revisions.iter().rev())
                    .find(|revision| revision.workflow.as_str() == name)
                    .map(|revision| revision.digest.clone());
            }
            if self.has(Fault::LiveOfFirstKept) {
                return (kept.revisions.iter())
                    .find(|revision| revision.workflow.as_str() == name)
                    .map(|revision| revision.digest.clone());
            }
            let beginning = self.has(Fault::LiveOfBeginning);
            (self.ordered(kept, &[]).into_iter())
                .find(|(live, _)| {
                    if beginning {
                        live.starts_with(name)
                    } else {
                        live == name
                    }
                })
                .map(|(_, digest)| digest)
        }))
    }

    fn keep(
        &self,
        space: &Space,
        deployment: &Deployment,
    ) -> impl Future<Output = Result<NonZeroU32, NotKept>> + Send {
        if self.has(Fault::KeepUnavailable) {
            return ready(Err(NotKept::Unavailable));
        }
        if self.has(Fault::KeepUnreadable) {
            return ready(Err(NotKept::Unreadable));
        }
        let kept = self.reading(space, |kept| self.kept(kept, deployment));
        ready(kept.unwrap_or_else(|not_read| match not_read {
            NotRead::Unavailable => Err(NotKept::Unavailable),
            NotRead::Unreadable => Err(NotKept::Unreadable),
        }))
    }

    fn deployment(
        &self,
        space: &Space,
        number: NonZeroU32,
    ) -> impl Future<Output = Result<Option<kinegraph_releases::Deployment>, NotRead>> + Send {
        if self.has(Fault::WholeOfAnySpace) {
            let spaces = self.spaces.lock().unwrap();
            return ready(Ok((spaces.values().flat_map(|kept| &kept.deployments))
                .find(|deployment| deployment.number == number)
                .cloned()));
        }
        ready(self.reading(space, |kept| {
            let found = (kept.deployments.iter())
                .find(|deployment| deployment.number == number)
                .cloned();
            if self.has(Fault::PastLastAnswered) && number.get() > kept.last {
                return kept.deployments.last().cloned();
            }
            found
        }))
    }
}
