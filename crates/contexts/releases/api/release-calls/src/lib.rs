// SPDX-License-Identifier: Apache-2.0
//! releases' calls `deploy`, `plan` and `deployment`, as API §7.2 states them: each a call in a space, [`DEPLOY`], which needs the permission `deploy`, and [`PLAN`], which needs `plan`, each with a body read within [`DEPLOYMENT_BODY`], and [`DEPLOYMENT`], which needs `read`; and what answers each that access's judge admitted, [`answer_deploy`], [`answer_plan`] and [`answer_deployment`], through releases' use cases over what keeps the deployments.
//!
//! An admitted body is validated against the definition of its call's body in its published schema by the one validator, and only then read by its type, by access's reader of a body, so a body that the call does not take is `malformed` with the first violation, in the validator's words (types §2.5). What a deployment is given, the body of `deploy` and of `plan`, is held between the two to a value's bound, a label's text and its evidence, and is `malformed` at the place past it. The schema and the bounds state all that a body can break before the deployment's stages judge it; a body carries no `protocol` (API §3, step 5). What the use case gives is then the reply, or the problem of why it gave none: of `deploy`, `deployment_refused`, with the refusal whole as its details; of `plan`, a refusal is a reply, with status 200; of `deployment`, `not_found` for a number of no deployment kept whole; of each, `unavailable`, with no `Retry-After`, where what keeps the deployments did not serve the call, and `internal_error` where what it holds, or what the deployment wrote of a stated object, is not read back as it was kept (API §4).
//!
//! The server reads its clock once as it takes a `deploy`, and hands the instant to [`answer_deploy`] with the name of the principal that made it: the call reads no clock of its own.

mod body;
mod deploy;
mod deployment;
mod plan;

pub use deploy::{DEPLOY, DEPLOYMENT_BODY, answer_deploy};
pub use deployment::{DEPLOYMENT, answer_deployment};
pub use plan::{PLAN, answer_plan};
