// SPDX-License-Identifier: Apache-2.0
//! What releases' calls ask: to deploy, and to read what was deployed (API §7.2). Each use case answers its call's body with its call's reply, in releases' published language, asking the port [`KeptDeployments`] for what it keeps; or says why it answers none, each reason with the answer that the calls give it (API §4).
//!
//! [`workflows`] lists a space's workflows, as a list of API §5: `next` is a text that the use case makes, the name of the last workflow of a page after which more remain, and `after` is read back as a workflow's name, so an `after` that names none is one that the server did not make. [`revision`] answers one revision of a workflow, by its digest, as it was kept: its document and its manifests, each read from its text as a JSON object, and not checked, since a revision is named by what it holds and a caller can work its digest out.
//!
//! [`KeptDeployments`]: kept_deployments::KeptDeployments

mod revision;
mod workflows;

pub use revision::{NotAnswered, revision};
pub use workflows::{NotListed, workflows};
