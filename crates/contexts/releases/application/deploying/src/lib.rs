// SPDX-License-Identifier: Apache-2.0
//! What releases' calls ask: to deploy, to plan, and to read what was deployed (API §7.2); and what a start asks of releases, the live revision of one workflow, and what a start or a run's step asks, a kept revision's checked graph. Each use case answers its call's body with its call's reply, in releases' published language, asking the port [`KeptDeployments`] for what it keeps; or says why it answers none.
//!
//! [`deploy`] keeps in a space the deployment that its body states, judged against what is live by the first two stages, and answers its number and its changes; where another deployment was kept in the space since what is live was read, it judges the deployment again against the space as that one left it, at the same instant (deployments §5). It is kept whole: who made it and when, which its caller gives, the server's clock read once as it took the request; whether it pruned; its labels, its evidence and its changes. [`plan`] judges the same body as [`deploy`] does, and answers the changes or the refusal, keeping nothing (deployments §6). [`deployment`] reads one deployment back by its number, as it was kept.
//!
//! [`workflows`] lists a space's workflows, each that has a revision kept, a retired one with no live revision, as a list of API §5: `next` is a text that the use case makes, the name of the last workflow of a page after which more remain, and `after` is read back as a workflow's name, so an `after` not written as a workflow's name is one that the server did not make; one written as a name, of a workflow of the space or not, is read past, as the port reads it. [`revision`] answers one revision of a workflow, by its digest, as it was kept: its document and its manifests, read and held to its workflow and its digest, not checked, as a live revision that a deployment replaces is read; texts that it cannot so read and hold, it answers as unreadable.
//!
//! [`live_revision`] answers the digest of a workflow's live revision in a space, or none where it has none. [`checked_graph`] answers the graph of a revision kept under a digest: read so, and checked by this build's check beside the manifests that it was kept with, as a revision that a deployment states by its digest is checked; the check's findings where it refuses it, whole.
//!
//! [`KeptDeployments`]: kept_deployments::KeptDeployments

mod checked_graph;
mod deploy;
mod deployment;
mod live_revision;
mod plan;
mod revision;
mod workflows;

pub use checked_graph::{NotChecked, checked_graph};
pub use deploy::{NotDeployed, deploy};
pub use deployment::deployment;
pub use kept_deployments::NotRead;
pub use live_revision::live_revision;
pub use plan::{NotPlanned, plan};
pub use revision::{NotAnswered, revision};
pub use workflows::{NotListed, workflows};
