// SPDX-License-Identifier: Apache-2.0
//! What a deployment refuses and what it makes (`docs/spec/deployments.md` §3, §5, §6, §8): the reasons of its first two stages, or the revisions that it states, made live over what is live in a space, and the changes that it makes, each with what differs in it.
//!
//! A [`Revision`] is a document together with the manifests of the kinds that it names, named by its digest (deployments §1). Only a graph that the check made, beside the document that the check made it of or one of its canonical form, makes one, so a revision that nothing checked cannot be given here; and the digest is the check's, of the object that deployments §1 states, so one document beside the same manifests is one revision however often it is made (law D3).
//!
//! [`Live`] is what is live in a space: at most one revision of each workflow (law D2). It is given by [`Live::read`] as what was kept, each revision by its workflow and its digest, its texts unread: a live revision's texts are read by [`make`] only where a revision stated takes its place, for what differs, and are held to its digest, and nothing of it is checked again, since the second stage checks only what a deployment states and this build does not judge the third, which will read more of what is live. Texts that cannot be read so, or make another digest, are [`Unmade::KeptAstray`]. [`make`] makes the revisions that a deployment states live over it, and gives what is [`Made`]: what is live after, the revisions that became live, and the changes, in the order of their workflows' names (deployments §7). A workflow that has no live revision is added; one whose live revision is another is changed, with what differs between the two (deployments §6); one whose live revision stays is no change, so a deployment made again over what it left makes none (law D5). A live workflow that the deployment does not state is retired where it prunes ([`Prune::Retire`]), and stays as it is where it does not ([`Prune::Leave`]).
//!
//! [`deploy`] judges what a deployment is [`Given`] by the first two stages of deployments §3, the workflows [`Stated`] by a document or by the digest of a revision [`Kept`], and refuses it with every reason of the first stage that finds one, as `releases`' refusal; or makes what passed through [`make`]. Where the texts given back for a revision kept are not the revision that they were kept as, one stated or a live one that a revision stated replaces, it makes nothing and says so apart from any refusal, as [`Unmade::KeptAstray`]: the store's fault, not the deployment's. The deployment's number and its keeping are the store's.
//!
//! [`Kept::revision`] reads a revision's kept texts as the [`KeptRevision`] that they are, held to its workflow and its digest and not checked: the one way in which kept texts are read. [`Kept::checked`] is the one check of a kept revision, beside the manifests that it was kept with, which a revision stated by its digest and one that a start or a run's step reads both pass. A revision stated by its digest is read so before it is checked again, what differs from a live revision that a deployment replaces is read so, and so is a revision that is asked for as it was kept; texts that it does not read are astray wherever they are read.
//!
//! Everything here takes values and gives values: no clock, no store and no network.

mod deploy;
mod differs;
mod kept_revision;
mod live;
mod make;
mod revision;

pub use deploy::{Given, Kept, Stated, Unmade, deploy};
pub use kept_revision::{KeptRevision, Unchecked};
pub use live::Live;
pub use make::{Made, Prune, make};
pub use revision::{NotItsDocument, Revision};
