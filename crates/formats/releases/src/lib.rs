// SPDX-License-Identifier: Apache-2.0
//! The published language of releases: the body and the reply of each of its calls `deploy`, `workflows` and `revision`, and the refusal of a deployment that is not made (API §7.2).
//!
//! A deployment is the one act that makes revisions live, for every workflow of a space that it covers, and a change is one difference that it makes (`docs/spec/releases.md`, `docs/spec/deployments.md`). A body is written as its call takes it, and holds no member that its call does not take, as the server refuses such a member (API §1). A reply may hold members that a client does not know, and the client reads past them (API §9). The types are written, and of them the body of `deploy` alone is read too, as a server reads it once its schema has passed it.
//!
//! A body is named by its call, and a reply by its call and `Reply`. Where the call's name is a word that this context owns for what the reply holds, as `revision` and `workflows` are, the body is named by its call and `Body`, so that the name of what it holds is never the name of a body that holds none of it.
//!
//! A workflow's name, a digest, a node's id and a kind with its version are the types of `crates/formats/graphs`, and are named nowhere else. Where a stage of a deployment judges what a body carries, the body carries it as it was written, so that nothing refuses it before that stage (deployments §3): a document and a manifest as JSON objects, and the digest of a revision that a deployment states by its name as a text.

mod deploy;
mod refusal;
mod revision;
mod workflows;

pub use deploy::{Change, Deploy, DeployReply, Differs, StatedWorkflow};
pub use refusal::{AloneReason, GivenReason, Refusal, TogetherReason};
pub use revision::{RevisionBody, RevisionReply};
pub use workflows::{Workflow, WorkflowsBody, WorkflowsReply};
